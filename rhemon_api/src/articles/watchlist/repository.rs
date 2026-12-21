// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::{
    accounts::IdentityId,
    articles::{
        ArticleId,
        repository::{ArticleHeadRow, author_lock_key},
    },
    pagination::TimestampCursor,
};

const WATCHLIST_LOCK_NAMESPACE: i32 = 0x7761_7463;

#[derive(sqlx::FromRow)]
pub(super) struct WatchedArticleRow {
    #[sqlx(flatten)]
    pub(super) article: ArticleHeadRow,
    pub(super) watched_at: String,
    pub(super) watched_at_micros: i64,
    pub(super) last_changed_at: String,
}

pub(super) async fn lock_watchlist(
    connection: &mut PgConnection,
    account: IdentityId,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1, $2)")
        .bind(WATCHLIST_LOCK_NAMESPACE)
        .bind(author_lock_key(account))
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn count_watched_articles(
    connection: &mut PgConnection,
    account: IdentityId,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT count(*) FROM article_watches WHERE identity_id = $1")
        .bind(account)
        .fetch_one(connection)
        .await
}

pub(super) async fn is_watched(
    executor: impl PgExecutor<'_>,
    account: IdentityId,
    article: ArticleId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM article_watches WHERE identity_id = $1 AND article_id = $2
         )",
    )
    .bind(account)
    .bind(article)
    .fetch_one(executor)
    .await
}

pub(super) async fn insert_watch(
    connection: &mut PgConnection,
    account: IdentityId,
    article: ArticleId,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO article_watches (identity_id, article_id) VALUES ($1, $2)")
        .bind(account)
        .bind(article)
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn delete_watch(
    executor: impl PgExecutor<'_>,
    account: IdentityId,
    article: ArticleId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM article_watches WHERE identity_id = $1 AND article_id = $2")
        .bind(account)
        .bind(article)
        .execute(executor)
        .await?;
    Ok(())
}

pub(super) async fn list_watched_articles(
    executor: impl PgExecutor<'_>,
    account: IdentityId,
    before: Option<TimestampCursor>,
    limit: i64,
) -> Result<Vec<WatchedArticleRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT articles.id,
                articles.head_revision_id,
                articles.slug,
                articles.language,
                articles.text_kind,
                articles.title,
                articles.title_redacted,
                to_char(watches.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                    AS watched_at,
                (extract(epoch FROM watches.created_at) * 1000000)::int8 AS watched_at_micros,
                to_char(heads.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                    AS last_changed_at
         FROM article_watches AS watches
         JOIN articles ON articles.id = watches.article_id
         JOIN article_revisions AS heads ON heads.id = articles.head_revision_id
         WHERE watches.identity_id = $1
             AND (watches.created_at, watches.article_id) < (
                 COALESCE('epoch'::timestamptz + $2 * interval '1 microsecond', 'infinity'),
                 $3
             )
         ORDER BY watches.created_at DESC, watches.article_id DESC
         LIMIT $4",
    )
    .bind(account)
    .bind(before.map(|cursor| cursor.micros))
    .bind(before.map_or(Uuid::max(), |cursor| cursor.id))
    .bind(limit)
    .fetch_all(executor)
    .await
}
