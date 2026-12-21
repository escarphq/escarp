// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::TranslationAction;
use crate::{
    accounts::IdentityId,
    articles::{ArticleId, ArticleLookup, RevisionId, repository::LookupKeys},
    content_language::ContentLanguage,
};

const TRANSLATION_GROUP_LOCK_NAMESPACE: i32 = 0x7472_616e;

#[derive(sqlx::FromRow)]
pub(super) struct LinkUsage {
    pub(super) count: i64,
    pub(super) reset_seconds: Option<f64>,
}

#[derive(sqlx::FromRow)]
pub(super) struct GroupedArticleRow {
    pub(super) id: ArticleId,
    pub(super) language: String,
    pub(super) translation_group_id: Option<Uuid>,
}

#[derive(sqlx::FromRow)]
pub(super) struct SourceArticleRow {
    pub(super) id: ArticleId,
    pub(super) language: String,
    pub(super) translation_group_id: Option<Uuid>,
    pub(super) text_kind: String,
}

#[derive(sqlx::FromRow)]
pub(super) struct TranslationRow {
    pub(super) article_id: ArticleId,
    pub(super) language: String,
    pub(super) slug: String,
    pub(super) title: String,
    pub(super) translation_group_id: Option<Uuid>,
    pub(super) requested: bool,
}

pub(super) async fn list_translations(
    pool: &PgPool,
    article: &ArticleLookup,
) -> Result<Vec<TranslationRow>, sqlx::Error> {
    let keys = LookupKeys::from(article);
    sqlx::query_as(
        "WITH requested AS MATERIALIZED (
             SELECT id, language, slug, title, translation_group_id
             FROM articles
             WHERE id = COALESCE(
                 $1,
                 (SELECT article_id FROM article_addresses
                 WHERE language = $2 AND slug = $3 AND redacted_at IS NULL)
             )
         )
         SELECT id AS article_id, language, slug, title, translation_group_id, true AS requested
         FROM requested
         UNION ALL
         SELECT articles.id, articles.language, articles.slug, articles.title,
                articles.translation_group_id, false
         FROM requested
         JOIN articles ON articles.translation_group_id = requested.translation_group_id
         WHERE articles.id <> requested.id",
    )
    .bind(keys.id)
    .bind(keys.language)
    .bind(keys.slug)
    .fetch_all(pool)
    .await
}

pub(super) async fn lock_articles(
    connection: &mut PgConnection,
    articles: &[ArticleId],
) -> Result<Vec<GroupedArticleRow>, sqlx::Error> {
    let articles: Vec<Uuid> = articles.iter().map(ArticleId::as_uuid).collect();
    sqlx::query_as(
        "SELECT id, language, translation_group_id
         FROM articles
         WHERE id = ANY($1)
         ORDER BY id
         FOR NO KEY UPDATE",
    )
    .bind(articles)
    .fetch_all(connection)
    .await
}

pub(super) async fn lock_article_of_revision(
    connection: &mut PgConnection,
    revision: RevisionId,
) -> Result<SourceArticleRow, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, language, translation_group_id, text_kind
         FROM articles
         WHERE id = (SELECT article_id FROM article_revisions WHERE id = $1)
         FOR NO KEY UPDATE",
    )
    .bind(revision)
    .fetch_one(connection)
    .await
}

pub(super) async fn lock_groups(
    connection: &mut PgConnection,
    groups: &[Uuid],
) -> Result<(), sqlx::Error> {
    let mut keys: Vec<i32> = groups.iter().map(group_lock_key).collect();
    keys.sort_unstable();
    keys.dedup();
    for key in keys {
        sqlx::query("SELECT pg_advisory_xact_lock($1, $2)")
            .bind(TRANSLATION_GROUP_LOCK_NAMESPACE)
            .bind(key)
            .execute(&mut *connection)
            .await?;
    }
    Ok(())
}

fn group_lock_key(group: &Uuid) -> i32 {
    let (high, low) = group.as_u64_pair();
    let folded = high ^ low;
    (folded ^ (folded >> 32)) as i32
}

pub(super) async fn count_members(
    connection: &mut PgConnection,
    group: Uuid,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT count(*) FROM articles WHERE translation_group_id = $1")
        .bind(group)
        .fetch_one(connection)
        .await
}

pub(super) async fn find_member(
    connection: &mut PgConnection,
    group: Uuid,
    language: ContentLanguage,
) -> Result<Option<ArticleId>, sqlx::Error> {
    sqlx::query_scalar("SELECT id FROM articles WHERE translation_group_id = $1 AND language = $2")
        .bind(group)
        .bind(language.as_str())
        .fetch_optional(connection)
        .await
}

pub(super) async fn update_group(
    connection: &mut PgConnection,
    article: ArticleId,
    group: Option<Uuid>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE articles SET translation_group_id = $2 WHERE id = $1")
        .bind(article)
        .bind(group)
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn insert_change(
    connection: &mut PgConnection,
    group: Uuid,
    action: TranslationAction,
    article: ArticleId,
    linked_article: Option<ArticleId>,
    actor: IdentityId,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO article_translation_changes
             (id, group_id, action, article_id, linked_article_id, actor_id)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(Uuid::now_v7())
    .bind(group)
    .bind(action.as_str())
    .bind(article)
    .bind(linked_article)
    .bind(actor)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn find_link_changes_of_account(
    connection: &mut PgConnection,
    account: IdentityId,
    window: Duration,
) -> Result<LinkUsage, sqlx::Error> {
    sqlx::query_as(
        "SELECT count(*) AS count,
                $2 - extract(epoch FROM now() - min(created_at))::float8 AS reset_seconds
         FROM article_translation_changes
         WHERE actor_id = $1
             AND action IN ('linked', 'unlinked')
             AND created_at > now() - make_interval(secs => $2)",
    )
    .bind(account)
    .bind(window.as_secs_f64())
    .fetch_one(connection)
    .await
}
