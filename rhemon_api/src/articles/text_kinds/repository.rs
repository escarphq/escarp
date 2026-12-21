// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::PgConnection;
use uuid::Uuid;

use super::TextKind;
use crate::{
    accounts::IdentityId,
    articles::{ArticleId, ArticleLookup, RevisionId, repository::LookupKeys},
};

#[derive(sqlx::FromRow)]
pub(super) struct LockedArticleRow {
    pub(super) id: ArticleId,
    pub(super) head_revision_id: RevisionId,
    pub(super) text_kind: String,
}

#[derive(sqlx::FromRow)]
pub(super) struct TextKindUsage {
    pub(super) count: i64,
    pub(super) reset_seconds: Option<f64>,
}

pub(super) struct NewTextKindChange {
    pub(super) id: Uuid,
    pub(super) article: ArticleId,
    pub(super) previous_text_kind: TextKind,
    pub(super) text_kind: TextKind,
    pub(super) actor: IdentityId,
    pub(super) after_revision: RevisionId,
}

pub(super) async fn lock_article(
    connection: &mut PgConnection,
    article: &ArticleLookup,
) -> Result<Option<LockedArticleRow>, sqlx::Error> {
    let keys = LookupKeys::from(article);
    sqlx::query_as(
        "SELECT id, head_revision_id, text_kind
         FROM articles
         WHERE id = COALESCE(
             $1,
             (SELECT article_id FROM article_addresses
                 WHERE language = $2 AND slug = $3 AND redacted_at IS NULL)
         )
         FOR NO KEY UPDATE",
    )
    .bind(keys.id)
    .bind(keys.language)
    .bind(keys.slug)
    .fetch_optional(connection)
    .await
}

pub(super) async fn update_text_kind(
    connection: &mut PgConnection,
    article: ArticleId,
    text_kind: TextKind,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE articles SET text_kind = $2 WHERE id = $1")
        .bind(article)
        .bind(text_kind.as_str())
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn insert_text_kind_change(
    connection: &mut PgConnection,
    change: &NewTextKindChange,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO article_text_kind_changes
             (id, article_id, previous_text_kind, text_kind, actor_id, after_revision_id)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(change.id)
    .bind(change.article)
    .bind(change.previous_text_kind.as_str())
    .bind(change.text_kind.as_str())
    .bind(change.actor)
    .bind(change.after_revision)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn find_changes_of_account(
    connection: &mut PgConnection,
    account: IdentityId,
    window: Duration,
) -> Result<TextKindUsage, sqlx::Error> {
    sqlx::query_as(
        "SELECT count(*) AS count,
                $2 - extract(epoch FROM now() - min(created_at))::float8 AS reset_seconds
         FROM article_text_kind_changes
         WHERE actor_id = $1 AND created_at > now() - make_interval(secs => $2)",
    )
    .bind(account)
    .bind(window.as_secs_f64())
    .fetch_one(connection)
    .await
}

pub(super) async fn find_changes_of_article(
    connection: &mut PgConnection,
    article: ArticleId,
    window: Duration,
) -> Result<TextKindUsage, sqlx::Error> {
    sqlx::query_as(
        "SELECT count(*) AS count,
                $2 - extract(epoch FROM now() - min(created_at))::float8 AS reset_seconds
         FROM article_text_kind_changes
         WHERE article_id = $1 AND created_at > now() - make_interval(secs => $2)",
    )
    .bind(article)
    .bind(window.as_secs_f64())
    .fetch_one(connection)
    .await
}
