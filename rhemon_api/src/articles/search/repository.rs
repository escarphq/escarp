// SPDX-License-Identifier: AGPL-3.0-only

use std::{collections::HashSet, time::Duration};

use futures_util::TryStreamExt;
use sqlx::PgPool;
use uuid::Uuid;

use super::{engine::IndexHandle, index_repository};
use crate::articles::{ArticleId, RevisionId};
use crate::queues::{AFTER_REPEATED_FAILURES, QueueBacklog, queue_backlog_columns};

#[derive(sqlx::FromRow)]
pub(super) struct CurrentArticleRow {
    pub(super) article_id: ArticleId,
    pub(super) slug: String,
    pub(super) language: String,
    pub(super) text_kind: String,
    pub(super) title: String,
    pub(super) updated_at: String,
    pub(super) search_version: i64,
}

#[derive(sqlx::FromRow)]
pub(super) struct PublishedArticleRow {
    pub(super) article_id: ArticleId,
    pub(super) revision_id: RevisionId,
    pub(super) search_version: i64,
    pub(super) language: String,
    pub(super) document: String,
}

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub(super) struct ArticleVersion {
    pub(super) article_id: ArticleId,
    pub(super) search_version: i64,
}

pub(super) async fn find_current_articles(
    db: &PgPool,
    articles: &[Uuid],
) -> Result<Vec<CurrentArticleRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id AS article_id,
                slug,
                language,
                text_kind,
                title,
                to_char(updated_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at,
                search_version
         FROM articles
         WHERE id = ANY($1)",
    )
    .bind(articles)
    .fetch_all(db)
    .await
}

pub(super) async fn load_published_articles(
    db: &PgPool,
    selection: Option<&[Uuid]>,
    after: Option<ArticleId>,
    limit: i64,
    max_document_bytes: usize,
) -> Result<Vec<PublishedArticleRow>, sqlx::Error> {
    let mut rows = sqlx::query_as::<_, PublishedArticleRow>(
        "SELECT articles.id AS article_id,
                revisions.id AS revision_id,
                articles.search_version,
                articles.language,
                revisions.document::text AS document
         FROM articles
         JOIN article_revisions AS revisions ON revisions.id = articles.head_revision_id
         WHERE ($1::uuid[] IS NULL OR articles.id = ANY($1))
             AND ($2::uuid IS NULL OR articles.id > $2)
         ORDER BY articles.id
         LIMIT $3",
    )
    .bind(selection)
    .bind(after)
    .bind(limit)
    .fetch(db);
    let mut articles = Vec::new();
    let mut document_bytes = 0;
    while let Some(article) = rows.try_next().await? {
        document_bytes += article.document.len();
        articles.push(article);
        if document_bytes >= max_document_bytes {
            break;
        }
    }
    Ok(articles)
}

pub(super) async fn claim_changed_articles(
    db: &PgPool,
    limit: i64,
    lease: Duration,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "WITH claimed AS (
             SELECT article_id
             FROM article_search_outbox
             WHERE available_at <= now()
                 AND EXISTS (SELECT FROM article_search_indexes WHERE state <> 'retired')
             ORDER BY available_at
             LIMIT $1
             FOR UPDATE SKIP LOCKED
         )
         UPDATE article_search_outbox AS outbox
         SET attempts = attempts + 1,
             available_at = now() + make_interval(secs => $2)
         FROM claimed
         WHERE outbox.article_id = claimed.article_id
         RETURNING outbox.article_id",
    )
    .bind(limit)
    .bind(lease.as_secs_f64())
    .fetch_all(db)
    .await
}

pub(super) async fn release_changed_articles(
    db: &PgPool,
    articles: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE article_search_outbox
         SET attempts = greatest(attempts - 1, 0), available_at = now()
         WHERE article_id = ANY($1)",
    )
    .bind(articles)
    .execute(db)
    .await?;
    Ok(())
}

pub(super) async fn complete_changed_articles(
    db: &PgPool,
    indexes: &[IndexHandle],
    articles: &[ArticleVersion],
) -> Result<bool, sqlx::Error> {
    let Some(highest) = articles.iter().map(|article| article.search_version).max() else {
        return Ok(true);
    };
    let (ids, versions) = split_versions(articles);
    let mut transaction = db.begin().await?;
    sqlx::query("LOCK TABLE article_search_indexes IN ROW EXCLUSIVE MODE")
        .execute(&mut *transaction)
        .await?;
    let known = index_repository::list_indexes(&mut *transaction).await?;
    if !known
        .first()
        .is_some_and(|newest| indexes.contains(&newest.handle))
    {
        return Ok(false);
    }
    let names: Vec<&str> = indexes.iter().map(|index| index.name.as_str()).collect();
    sqlx::query(
        "DELETE FROM article_search_outbox
         WHERE article_id IN (
             SELECT outbox.article_id
             FROM article_search_outbox AS outbox
             JOIN unnest($1::uuid[], $2::bigint[]) AS indexed (article_id, search_version)
                 ON indexed.article_id = outbox.article_id
                 AND indexed.search_version >= outbox.search_version
             FOR UPDATE OF outbox SKIP LOCKED
         )",
    )
    .bind(&ids)
    .bind(&versions)
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "WITH written AS (
             SELECT name
             FROM article_search_indexes
             WHERE name = ANY($1) AND indexed_version < $2
             ORDER BY name
             FOR UPDATE
         )
         UPDATE article_search_indexes AS indexes
         SET indexed_version = $2
         FROM written
         WHERE indexes.name = written.name",
    )
    .bind(names)
    .bind(highest)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(true)
}

pub(super) async fn postpone_articles(
    db: &PgPool,
    articles: &[ArticleVersion],
    first_delay: Duration,
    longest_delay: Duration,
) -> Result<(), sqlx::Error> {
    if articles.is_empty() {
        return Ok(());
    }
    let (ids, versions) = split_versions(articles);
    let mut transaction = db.begin().await?;
    sqlx::query("SELECT FROM articles WHERE id = ANY($1) ORDER BY id FOR KEY SHARE")
        .bind(&ids)
        .execute(&mut *transaction)
        .await?;
    sqlx::query(
        "INSERT INTO article_search_outbox AS outbox
             (article_id, search_version, attempts, available_at)
         SELECT article_id, search_version, 1, now() + make_interval(secs => $3)
         FROM unnest($1::uuid[], $2::bigint[]) AS postponed (article_id, search_version)
         ORDER BY article_id
         ON CONFLICT (article_id) DO UPDATE
         SET available_at = now() + make_interval(
                 secs => least($3 * power(2, least(greatest(outbox.attempts - 1, 0), 20)), $4)
             )
         WHERE outbox.search_version = excluded.search_version",
    )
    .bind(&ids)
    .bind(&versions)
    .bind(first_delay.as_secs_f64())
    .bind(longest_delay.as_secs_f64())
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await
}

fn split_versions(articles: &[ArticleVersion]) -> (Vec<Uuid>, Vec<i64>) {
    articles
        .iter()
        .map(|article| (article.article_id.as_uuid(), article.search_version))
        .unzip()
}

pub(super) async fn find_last_search_version(db: &PgPool) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT last_value FROM article_search_version_seq")
        .fetch_one(db)
        .await
}

pub(super) async fn skip_search_versions(db: &PgPool, version: i64) -> Result<(), sqlx::Error> {
    let mut transaction = db.begin().await?;
    sqlx::query("SET LOCAL lock_timeout = '5s'")
        .execute(&mut *transaction)
        .await?;
    sqlx::query("LOCK TABLE articles, article_search_outbox IN EXCLUSIVE MODE")
        .execute(&mut *transaction)
        .await?;
    let last_version: i64 = sqlx::query_scalar("SELECT last_value FROM article_search_version_seq")
        .fetch_one(&mut *transaction)
        .await?;
    if last_version >= version {
        return Ok(());
    }
    sqlx::query("SELECT setval('article_search_version_seq', $1)")
        .bind(version)
        .execute(&mut *transaction)
        .await?;
    sqlx::query(
        "WITH previous AS (
             SELECT id, search_version
             FROM articles
             WHERE id IN (SELECT article_id FROM article_search_outbox)
             FOR UPDATE
         ),
         skipped AS (
             UPDATE articles
             SET search_version = 0
             FROM previous
             WHERE articles.id = previous.id
             RETURNING articles.id, articles.head_revision_id, articles.search_version,
                       previous.search_version AS previous_version
         )
         UPDATE article_previews
         SET search_version = skipped.search_version
         FROM skipped
         WHERE article_previews.article_id = skipped.id
             AND article_previews.revision_id = skipped.head_revision_id
             AND article_previews.search_version = skipped.previous_version",
    )
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await
}

pub(super) async fn list_article_versions(
    db: &PgPool,
    after: Option<ArticleId>,
    limit: i64,
) -> Result<Vec<ArticleVersion>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id AS article_id, search_version
         FROM articles
         WHERE $1::uuid IS NULL OR id > $1
         ORDER BY id
         LIMIT $2",
    )
    .bind(after)
    .bind(limit)
    .fetch_all(db)
    .await
}

pub(super) async fn find_article_versions(
    db: &PgPool,
    articles: &[Uuid],
) -> Result<Vec<ArticleVersion>, sqlx::Error> {
    sqlx::query_as("SELECT id AS article_id, search_version FROM articles WHERE id = ANY($1)")
        .bind(articles)
        .fetch_all(db)
        .await
}

pub(super) async fn find_waiting_articles(
    db: &PgPool,
    articles: &[Uuid],
) -> Result<HashSet<Uuid>, sqlx::Error> {
    let waiting: Vec<Uuid> = sqlx::query_scalar(
        "SELECT article_id FROM article_search_outbox WHERE article_id = ANY($1)",
    )
    .bind(articles)
    .fetch_all(db)
    .await?;
    Ok(waiting.into_iter().collect())
}

pub(crate) async fn search_indexing_backlog(db: &PgPool) -> Result<QueueBacklog, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        queue_backlog_columns!("available_at"),
        " FROM article_search_outbox"
    ))
    .bind(AFTER_REPEATED_FAILURES)
    .fetch_one(db)
    .await
}
