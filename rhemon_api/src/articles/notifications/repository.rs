// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::{PgConnection, PgExecutor, PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::{
    accounts::{IdentityId, IdentityKind},
    pagination::TimestampCursor,
};

const READ_SNAPSHOT: &str = "BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY";

macro_rules! events {
    () => {
        "SELECT 'comment_reply' AS kind, id, article_id, author_identity_id AS actor_id, created_at
         FROM (
             SELECT id, article_id, author_identity_id, created_at
             FROM article_comments
             WHERE parent_author_id = $1
                 AND author_identity_id <> $1
                 AND deletion IS NULL
                 AND created_at > now() - interval '90 days'
                 AND (created_at, id) < (
                     COALESCE('epoch'::timestamptz + $2 * interval '1 microsecond', 'infinity'),
                     $3
                 )
                 AND (created_at, id) > (
                     COALESCE('epoch'::timestamptz + $4 * interval '1 microsecond', '-infinity'),
                     $5
                 )
             ORDER BY created_at DESC, id DESC
             LIMIT $6
         ) AS replies
         UNION ALL
         SELECT 'article_commented', comments.*
         FROM article_watches AS watches
         CROSS JOIN LATERAL (
             SELECT id, article_id, author_identity_id, created_at
             FROM article_comments
             WHERE article_id = watches.article_id
                 AND created_at > GREATEST(watches.created_at, now() - interval '90 days')
                 AND author_identity_id <> $1
                 AND parent_author_id IS DISTINCT FROM $1
                 AND deletion IS NULL
                 AND (created_at, id) < (
                     COALESCE('epoch'::timestamptz + $2 * interval '1 microsecond', 'infinity'),
                     $3
                 )
                 AND (created_at, id) > (
                     COALESCE('epoch'::timestamptz + $4 * interval '1 microsecond', '-infinity'),
                     $5
                 )
             ORDER BY created_at DESC, id DESC
             LIMIT $6
         ) AS comments
         WHERE watches.identity_id = $1
         UNION ALL
         SELECT 'article_changed', revisions.*
         FROM article_watches AS watches
         CROSS JOIN LATERAL (
             SELECT id, article_id, author_identity_id, created_at
             FROM article_revisions
             WHERE article_id = watches.article_id
                 AND created_at > GREATEST(watches.created_at, now() - interval '90 days')
                 AND author_identity_id <> $1
                 AND (created_at, id) < (
                     COALESCE('epoch'::timestamptz + $2 * interval '1 microsecond', 'infinity'),
                     $3
                 )
                 AND (created_at, id) > (
                     COALESCE('epoch'::timestamptz + $4 * interval '1 microsecond', '-infinity'),
                     $5
                 )
             ORDER BY created_at DESC, id DESC
             LIMIT $6
         ) AS revisions
         WHERE watches.identity_id = $1"
    };
}

pub(super) struct EventRange {
    pub(super) account: IdentityId,
    pub(super) before: Option<TimestampCursor>,
    pub(super) after: Option<TimestampCursor>,
    pub(super) limit: i64,
}

#[derive(sqlx::FromRow)]
pub(super) struct NotificationRow {
    pub(super) id: Uuid,
    pub(super) kind: String,
    pub(super) created_at: String,
    pub(super) created_at_micros: i64,
    pub(super) actor_id: IdentityId,
    pub(super) actor_username: String,
    #[sqlx(try_from = "String")]
    pub(super) actor_kind: IdentityKind,
    pub(super) article_id: Uuid,
    pub(super) language: String,
    pub(super) slug: String,
    pub(super) title: String,
    pub(super) title_redacted: bool,
    pub(super) text_kind: String,
    pub(super) summary: Option<String>,
    pub(super) summary_redacted: Option<bool>,
}

pub(super) async fn begin_event_scan(
    db: &PgPool,
) -> Result<Transaction<'static, Postgres>, sqlx::Error> {
    let mut snapshot = db.begin_with(READ_SNAPSHOT).await?;
    sqlx::query("SET LOCAL enable_bitmapscan = off")
        .execute(&mut *snapshot)
        .await?;
    Ok(snapshot)
}

pub(super) async fn list_notifications(
    connection: &mut PgConnection,
    range: &EventRange,
) -> Result<Vec<NotificationRow>, sqlx::Error> {
    sqlx::query_as(concat!(
        "WITH page AS (
             SELECT * FROM (",
        events!(),
        ") AS events
             ORDER BY created_at DESC, id DESC
             LIMIT $6
         )
         SELECT page.id,
                page.kind,
                to_char(page.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                    AS created_at,
                (extract(epoch FROM page.created_at) * 1000000)::int8 AS created_at_micros,
                page.actor_id,
                identities.username AS actor_username,
                identities.kind AS actor_kind,
                page.article_id,
                articles.language,
                articles.slug,
                articles.title,
                articles.title_redacted,
                articles.text_kind,
                article_revisions.summary,
                article_revisions.summary_redacted
         FROM page
         JOIN articles ON articles.id = page.article_id
         JOIN identities ON identities.id = page.actor_id
         LEFT JOIN article_revisions
             ON page.kind = 'article_changed' AND article_revisions.id = page.id
         ORDER BY page.created_at DESC, page.id DESC"
    ))
    .bind(range.account)
    .bind(range.before.map(|cursor| cursor.micros))
    .bind(range.before.map_or(Uuid::max(), |cursor| cursor.id))
    .bind(range.after.map(|cursor| cursor.micros))
    .bind(range.after.map_or(Uuid::nil(), |cursor| cursor.id))
    .bind(range.limit)
    .fetch_all(connection)
    .await
}

pub(super) async fn count_notifications(
    connection: &mut PgConnection,
    range: &EventRange,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "SELECT count(*) FROM (SELECT id FROM (",
        events!(),
        ") AS events LIMIT $6) AS counted"
    ))
    .bind(range.account)
    .bind(range.before.map(|cursor| cursor.micros))
    .bind(range.before.map_or(Uuid::max(), |cursor| cursor.id))
    .bind(range.after.map(|cursor| cursor.micros))
    .bind(range.after.map_or(Uuid::nil(), |cursor| cursor.id))
    .bind(range.limit)
    .fetch_one(connection)
    .await
}

pub(super) async fn find_read_marker(
    executor: impl PgExecutor<'_>,
    account: IdentityId,
) -> Result<Option<TimestampCursor>, sqlx::Error> {
    let marker: Option<(i64, Uuid)> = sqlx::query_as(
        "SELECT (extract(epoch FROM read_created_at) * 1000000)::int8, read_id
         FROM notification_reads
         WHERE identity_id = $1",
    )
    .bind(account)
    .fetch_optional(executor)
    .await?;
    Ok(marker.map(|(micros, id)| TimestampCursor { micros, id }))
}

pub(super) async fn advance_read_marker(
    executor: impl PgExecutor<'_>,
    account: IdentityId,
    notification: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "WITH seen AS (
             SELECT created_at, id FROM article_revisions WHERE id = $2
             UNION ALL
             SELECT created_at, id FROM article_comments WHERE id = $2
             ORDER BY created_at DESC
             LIMIT 1
         ),
         advanced AS (
             INSERT INTO notification_reads (identity_id, read_created_at, read_id)
             SELECT $1, created_at, id FROM seen
             ON CONFLICT (identity_id) DO UPDATE
             SET read_created_at = excluded.read_created_at, read_id = excluded.read_id
             WHERE (notification_reads.read_created_at, notification_reads.read_id)
                 < (excluded.read_created_at, excluded.read_id)
         )
         SELECT EXISTS (SELECT 1 FROM seen)",
    )
    .bind(account)
    .bind(notification)
    .fetch_one(executor)
    .await
}
