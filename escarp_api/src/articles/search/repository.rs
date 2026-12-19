// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::Value;
use sqlx::{PgConnection, PgPool};

use super::{
    entry::SearchEntry,
    query::{ArticleSearch, SearchCursor},
};
use crate::articles::{ArticleId, RevisionId};

const INDEX_VERSION: i32 = 1;
const MAX_CANDIDATES_PER_SOURCE: i64 = 1_000;

#[derive(sqlx::FromRow)]
pub(super) struct SearchRow {
    pub(super) article_id: ArticleId,
    pub(super) slug: String,
    pub(super) title: String,
    pub(super) updated_at: String,
    pub(super) body_text: String,
    pub(super) tier: i32,
    pub(super) rank: f32,
}

#[derive(sqlx::FromRow)]
pub(super) struct OutdatedArticleRow {
    pub(super) revision_id: RevisionId,
    pub(super) document: Value,
}

pub(in crate::articles) async fn save_search_entry(
    connection: &mut PgConnection,
    article: ArticleId,
    revision: RevisionId,
    entry: &SearchEntry,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO article_search_entries
             (article_id, revision_id, index_version, title_text, title_key, title_lexemes,
              lexemes, body_text)
         VALUES ($1, $2, $3, $4, $5, $6::tsvector, $7::tsvector, $8)
         ON CONFLICT (article_id) DO UPDATE
         SET revision_id = excluded.revision_id,
             index_version = excluded.index_version,
             title_text = excluded.title_text,
             title_key = excluded.title_key,
             title_lexemes = excluded.title_lexemes,
             lexemes = excluded.lexemes,
             body_text = excluded.body_text",
    )
    .bind(article)
    .bind(revision)
    .bind(INDEX_VERSION)
    .bind(&entry.title_text)
    .bind(&entry.title_key)
    .bind(&entry.title_lexemes)
    .bind(&entry.lexemes)
    .bind(&entry.body_text)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn list_outdated_articles(
    db: &PgPool,
    after: Option<ArticleId>,
    limit: i64,
) -> Result<Vec<ArticleId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT articles.id
         FROM articles
         LEFT JOIN article_search_entries AS entries
             ON entries.article_id = articles.id
             AND entries.revision_id = articles.head_revision_id
             AND entries.index_version >= $1
         WHERE entries.article_id IS NULL
             AND ($2::uuid IS NULL OR articles.id > $2)
         ORDER BY articles.id
         LIMIT $3",
    )
    .bind(INDEX_VERSION)
    .bind(after)
    .bind(limit)
    .fetch_all(db)
    .await
}

pub(super) async fn lock_article_for_indexing(
    connection: &mut PgConnection,
    article: ArticleId,
) -> Result<Option<OutdatedArticleRow>, sqlx::Error> {
    let head: Option<RevisionId> =
        sqlx::query_scalar("SELECT head_revision_id FROM articles WHERE id = $1 FOR NO KEY UPDATE")
            .bind(article)
            .fetch_optional(&mut *connection)
            .await?;
    sqlx::query_as(
        "SELECT revisions.id AS revision_id, revisions.document
         FROM article_revisions AS revisions
         WHERE revisions.id = $1
             AND NOT EXISTS (
                 SELECT FROM article_search_entries AS entries
                 WHERE entries.article_id = $2
                     AND entries.revision_id = $1
                     AND entries.index_version >= $3
             )",
    )
    .bind(head)
    .bind(article)
    .bind(INDEX_VERSION)
    .fetch_optional(connection)
    .await
}

pub(super) async fn configure_search_transaction(
    connection: &mut PgConnection,
    timeout: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "SELECT set_config('statement_timeout', $1, true),
                set_config('transaction_read_only', 'on', true),
                set_config('enable_seqscan', 'off', true),
                set_config('jit', 'off', true)",
    )
    .bind(timeout)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn search_articles(
    connection: &mut PgConnection,
    search: &ArticleSearch,
    after: Option<SearchCursor>,
    limit: i64,
) -> Result<Vec<SearchRow>, sqlx::Error> {
    let title_key = (!search.title_key.is_empty()).then_some(search.title_key.as_str());
    sqlx::query_as(
        "WITH input AS (
             SELECT $1::text AS title_text,
                    $2::text AS title_key,
                    $3::tsquery AS match_query,
                    $4::tsquery AS rank_query
         ),
         title_matches AS MATERIALIZED (
             SELECT article_id FROM article_search_entries WHERE title_lexemes @@ $3::tsquery
         ),
         text_matches AS MATERIALIZED (
             SELECT article_id FROM article_search_entries WHERE lexemes @@ $3::tsquery
         ),
         candidates AS (
             (SELECT article_id FROM article_search_entries
              WHERE title_text >= $1 AND title_text < $5
              ORDER BY title_text, article_id LIMIT $7)
             UNION
             (SELECT article_id FROM article_search_entries
              WHERE title_key >= $2 AND title_key < $6
              ORDER BY title_key, article_id LIMIT $7)
             UNION
             (SELECT article_id FROM title_matches ORDER BY article_id LIMIT $7)
             UNION
             (SELECT article_id FROM text_matches ORDER BY article_id LIMIT $7)
         ),
         ranked AS (
             SELECT entries.article_id,
                    entries.revision_id,
                    CASE
                        WHEN entries.title_text = input.title_text THEN 0
                        WHEN entries.title_key = input.title_key THEN 1
                        WHEN starts_with(entries.title_key, input.title_key || ' ') THEN 2
                        WHEN entries.title_lexemes @@ input.match_query
                            OR starts_with(entries.title_key, input.title_key)
                            OR starts_with(entries.title_text, input.title_text) THEN 3
                        ELSE 4
                    END AS tier,
                    coalesce(
                        ts_rank('{0.05, 0.2, 0.5, 1}', entries.lexemes, input.rank_query, 1)
                            + ts_rank(entries.title_lexemes, input.rank_query, 2),
                        0
                    )::real AS rank
             FROM candidates
             JOIN article_search_entries AS entries USING (article_id)
             CROSS JOIN input
         ),
         page AS (
             SELECT articles.id AS article_id,
                    articles.slug,
                    articles.title,
                    articles.updated_at,
                    ranked.tier,
                    ranked.rank
             FROM ranked
             JOIN articles
                 ON articles.id = ranked.article_id
                 AND articles.head_revision_id = ranked.revision_id
             WHERE $8::integer IS NULL
                 OR (ranked.tier, -ranked.rank, articles.id) > ($8, -$9::real, $10::uuid)
             ORDER BY ranked.tier, ranked.rank DESC, articles.id
             LIMIT $11
         )
         SELECT page.article_id,
                page.slug,
                page.title,
                to_char(page.updated_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at,
                entries.body_text,
                page.tier,
                page.rank
         FROM page
         JOIN article_search_entries AS entries USING (article_id)
         ORDER BY page.tier, page.rank DESC, page.article_id",
    )
    .bind(&search.title_text)
    .bind(title_key)
    .bind(search.match_query())
    .bind(search.rank_query())
    .bind(prefix_end(&search.title_text))
    .bind(title_key.map(prefix_end))
    .bind(MAX_CANDIDATES_PER_SOURCE)
    .bind(after.map(|cursor| cursor.tier))
    .bind(after.map(|cursor| cursor.rank))
    .bind(after.map(|cursor| cursor.article_id))
    .bind(limit)
    .persistent(false)
    .fetch_all(connection)
    .await
}

fn prefix_end(prefix: &str) -> String {
    format!("{prefix}{}", char::MAX)
}
