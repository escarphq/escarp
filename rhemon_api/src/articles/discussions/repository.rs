// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::value::RawValue;
use sqlx::{PgConnection, PgExecutor, types::Json};
use uuid::Uuid;

use super::{
    body::CommentBody,
    limits::{LONG_WINDOW, SHORT_WINDOW},
    models::{
        Comment, CommentAuthor, CommentCursor, CommentDeletion, CommentId, CommentListFilter,
        CommentState, ModeratedComment,
    },
    removals::{CommentRemovalEvent, CommentRemovalState},
};
use crate::{
    accounts::IdentityId,
    articles::{ArticleId, repository::author_lock_key},
};

const AUTHOR_COMMENTS_LOCK_NAMESPACE: i32 = 0x636f_6d6d;

#[derive(sqlx::FromRow)]
pub(super) struct CommentUsage {
    pub(super) short_count: i64,
    pub(super) long_count: i64,
    pub(super) short_reset_seconds: Option<f64>,
    pub(super) long_reset_seconds: Option<f64>,
}

pub(super) struct NewComment<'a> {
    pub(super) id: CommentId,
    pub(super) article: ArticleId,
    pub(super) parent: Option<CommentId>,
    pub(super) author: IdentityId,
    pub(super) body: &'a CommentBody,
}

#[derive(sqlx::FromRow)]
pub(super) struct ParentRow {
    pub(super) article_id: ArticleId,
    pub(super) is_reply: bool,
    pub(super) is_deleted: bool,
}

#[derive(sqlx::FromRow)]
pub(super) struct LockedCommentRow {
    pub(super) article_id: ArticleId,
    pub(super) author_identity_id: IdentityId,
    pub(super) version: i64,
    pub(super) deletion: Option<CommentDeletion>,
    pub(super) has_body: bool,
}

#[derive(sqlx::FromRow)]
pub(super) struct CommentRow {
    id: CommentId,
    article_id: ArticleId,
    pub(super) parent_id: Option<CommentId>,
    author_id: Option<IdentityId>,
    author_username: Option<String>,
    body: Option<Json<Box<RawValue>>>,
    version: i64,
    created_at: String,
    created_at_micros: i64,
    edited_at: Option<String>,
    deletion: Option<CommentDeletion>,
}

impl CommentRow {
    pub(super) fn cursor(&self) -> CommentCursor {
        CommentCursor {
            created_at_micros: self.created_at_micros,
            id: self.id,
        }
    }
}

impl From<CommentRow> for Comment {
    fn from(row: CommentRow) -> Self {
        Self {
            id: row.id,
            article_id: row.article_id,
            parent_id: row.parent_id,
            author: row
                .author_id
                .zip(row.author_username)
                .map(|(id, username)| CommentAuthor { id, username }),
            body: row.body.map(|Json(body)| body),
            version: row.version,
            created_at: row.created_at,
            edited_at: row.edited_at,
            deleted: row.deletion,
        }
    }
}

#[derive(sqlx::FromRow)]
pub(super) struct ThreadRow {
    #[sqlx(flatten)]
    pub(super) comment: CommentRow,
    pub(super) reply_count: i64,
}

#[derive(sqlx::FromRow)]
pub(super) struct ModeratedCommentRow {
    #[sqlx(flatten)]
    comment: CommentRow,
    deleted_at: Option<String>,
}

impl From<ModeratedCommentRow> for ModeratedComment {
    fn from(row: ModeratedCommentRow) -> Self {
        Self {
            comment: Comment::from(row.comment),
            deleted_at: row.deleted_at,
        }
    }
}

macro_rules! comment_columns {
    () => {
        "comments.id,
         comments.article_id,
         comments.parent_id,
         comments.version,
         to_char(comments.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
             AS created_at,
         (extract(epoch FROM comments.created_at) * 1000000)::int8 AS created_at_micros,
         to_char(comments.edited_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
             AS edited_at,
         comments.deletion"
    };
}

macro_rules! public_comment_columns {
    () => {
        concat!(
            comment_columns!(),
            ",
             CASE WHEN comments.deletion IS NULL THEN comments.author_identity_id END
                 AS author_id,
             CASE WHEN comments.deletion IS NULL THEN identities.username END
                 AS author_username,
             CASE WHEN comments.deletion IS NULL THEN comments.body END AS body"
        )
    };
}

macro_rules! removal_event_columns {
    () => {
        "id, comment_id, sequence, state, deletion,
         to_char(occurred_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')
             AS occurred_at"
    };
}

pub(super) async fn lock_author_comments(
    connection: &mut PgConnection,
    author: IdentityId,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1, $2)")
        .bind(AUTHOR_COMMENTS_LOCK_NAMESPACE)
        .bind(author_lock_key(author))
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn find_comment_usage(
    connection: &mut PgConnection,
    author: IdentityId,
) -> Result<CommentUsage, sqlx::Error> {
    sqlx::query_as(
        "SELECT count(*) FILTER (WHERE age < $2) AS short_count,
                count(*) AS long_count,
                $2 - max(age) FILTER (WHERE age < $2) AS short_reset_seconds,
                $3 - max(age) AS long_reset_seconds
         FROM (
             SELECT extract(epoch FROM now() - created_at)::float8 AS age
             FROM article_comments
             WHERE author_identity_id = $1
               AND created_at > now() - make_interval(secs => $3)
         ) AS recent",
    )
    .bind(author)
    .bind(SHORT_WINDOW.as_secs_f64())
    .bind(LONG_WINDOW.as_secs_f64())
    .fetch_one(connection)
    .await
}

pub(super) async fn matches_existing_comment(
    connection: &mut PgConnection,
    comment: &NewComment<'_>,
) -> Result<Option<bool>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT article_id = $2
                AND parent_id IS NOT DISTINCT FROM $3
                AND author_identity_id = $4
                AND body IS NOT DISTINCT FROM $5
         FROM article_comments
         WHERE id = $1",
    )
    .bind(comment.id)
    .bind(comment.article)
    .bind(comment.parent)
    .bind(comment.author)
    .bind(Json(comment.body))
    .fetch_optional(connection)
    .await
}

pub(super) async fn lock_parent(
    connection: &mut PgConnection,
    parent: CommentId,
) -> Result<Option<ParentRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT article_id, is_reply, deletion IS NOT NULL AS is_deleted
         FROM article_comments
         WHERE id = $1
         FOR SHARE",
    )
    .bind(parent)
    .fetch_optional(connection)
    .await
}

pub(super) async fn insert_comment(
    connection: &mut PgConnection,
    comment: &NewComment<'_>,
) -> Result<bool, sqlx::Error> {
    let inserted = sqlx::query(
        "INSERT INTO article_comments
             (id, article_id, parent_id, parent_author_id, author_identity_id, body, created_at)
         SELECT $1,
                $2,
                $3,
                (SELECT author_identity_id FROM article_comments WHERE id = $3),
                $4,
                $5,
                clock_timestamp()
         WHERE NOT EXISTS (SELECT 1 FROM comment_removal_events WHERE comment_id = $1)
             AND NOT EXISTS (SELECT 1 FROM article_revisions WHERE id = $1)
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(comment.id)
    .bind(comment.article)
    .bind(comment.parent)
    .bind(comment.author)
    .bind(Json(comment.body))
    .execute(connection)
    .await?;
    Ok(inserted.rows_affected() == 1)
}

pub(super) async fn lock_comment(
    connection: &mut PgConnection,
    id: CommentId,
) -> Result<Option<LockedCommentRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT article_id, author_identity_id, version, deletion, body IS NOT NULL AS has_body
         FROM article_comments
         WHERE id = $1
         FOR NO KEY UPDATE",
    )
    .bind(id)
    .fetch_optional(connection)
    .await
}

pub(super) async fn update_changed_body(
    connection: &mut PgConnection,
    id: CommentId,
    body: &CommentBody,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE article_comments
         SET body = $2, version = version + 1, edited_at = clock_timestamp()
         WHERE id = $1 AND body <> $2",
    )
    .bind(id)
    .bind(Json(body))
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn mark_deleted(
    connection: &mut PgConnection,
    id: CommentId,
    deletion: CommentDeletion,
    erase: bool,
    deleted_at: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE article_comments
         SET body = CASE WHEN $3 THEN NULL ELSE body END,
             deletion = COALESCE(deletion, $2),
             deleted_at = COALESCE(deleted_at, $4::timestamptz, now())
         WHERE id = $1",
    )
    .bind(id)
    .bind(deletion)
    .bind(erase)
    .bind(deleted_at)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn mark_restored(
    connection: &mut PgConnection,
    id: CommentId,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE article_comments SET deletion = NULL, deleted_at = NULL WHERE id = $1")
        .bind(id)
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn append_removal_event(
    connection: &mut PgConnection,
    id: Uuid,
    comment: CommentId,
    state: CommentRemovalState,
    deletion: Option<CommentDeletion>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO comment_removal_events (id, comment_id, sequence, state, deletion)
         SELECT $1, $2, COALESCE(max(sequence), 0) + 1, $3, $4
         FROM comment_removal_events
         WHERE comment_id = $2",
    )
    .bind(id)
    .bind(comment)
    .bind(state)
    .bind(deletion)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn import_removal_event(
    connection: &mut PgConnection,
    event: &CommentRemovalEvent,
) -> Result<bool, sqlx::Error> {
    let imported = sqlx::query(
        "INSERT INTO comment_removal_events
             (id, comment_id, sequence, state, deletion, occurred_at)
         VALUES ($1, $2, $3, $4, $5, $6::timestamptz)
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(event.id)
    .bind(event.comment_id)
    .bind(event.sequence)
    .bind(event.state)
    .bind(event.deletion)
    .bind(&event.occurred_at)
    .execute(connection)
    .await?;
    Ok(imported.rows_affected() == 1)
}

pub(super) async fn holds_removal_event(
    connection: &mut PgConnection,
    event: &CommentRemovalEvent,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM comment_removal_events
             WHERE id = $1 AND comment_id = $2 AND sequence = $3 AND state = $4)",
    )
    .bind(event.id)
    .bind(event.comment_id)
    .bind(event.sequence)
    .bind(event.state)
    .fetch_one(connection)
    .await
}

pub(super) async fn find_removal_event(
    connection: &mut PgConnection,
    id: Uuid,
) -> Result<Option<CommentRemovalEvent>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        removal_event_columns!(),
        " FROM comment_removal_events WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(connection)
    .await
}

pub(super) async fn find_effective_removal(
    connection: &mut PgConnection,
    comment: CommentId,
) -> Result<Option<CommentRemovalEvent>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        removal_event_columns!(),
        " FROM comment_removal_events
         WHERE comment_id = $1
         ORDER BY (state = 'erased') DESC, sequence DESC, (state = 'hidden') DESC, id
         LIMIT 1"
    ))
    .bind(comment)
    .fetch_optional(connection)
    .await
}

pub(super) async fn find_comment(
    executor: impl PgExecutor<'_>,
    id: CommentId,
) -> Result<Option<CommentRow>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        public_comment_columns!(),
        " FROM article_comments AS comments
         JOIN identities ON identities.id = comments.author_identity_id
         WHERE comments.id = $1"
    ))
    .bind(id)
    .fetch_optional(executor)
    .await
}

pub(super) async fn find_comments(
    executor: impl PgExecutor<'_>,
    ids: &[CommentId],
) -> Result<Vec<CommentRow>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        public_comment_columns!(),
        " FROM article_comments AS comments
         JOIN identities ON identities.id = comments.author_identity_id
         WHERE comments.id = ANY($1)"
    ))
    .bind(ids)
    .fetch_all(executor)
    .await
}

pub(super) async fn find_comment_for_moderation(
    executor: impl PgExecutor<'_>,
    id: CommentId,
) -> Result<Option<ModeratedCommentRow>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        comment_columns!(),
        ",
                comments.author_identity_id AS author_id,
                identities.username AS author_username,
                comments.body,
                to_char(comments.deleted_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                    AS deleted_at
         FROM article_comments AS comments
         JOIN identities ON identities.id = comments.author_identity_id
         WHERE comments.id = $1"
    ))
    .bind(id)
    .fetch_optional(executor)
    .await
}

pub(super) async fn list_threads(
    connection: &mut PgConnection,
    article: ArticleId,
    after: Option<CommentCursor>,
    limit: i64,
) -> Result<Vec<ThreadRow>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        public_comment_columns!(),
        ",
                visible_replies.reply_count
         FROM article_comments AS comments
         JOIN identities ON identities.id = comments.author_identity_id
         CROSS JOIN LATERAL (
             SELECT count(*) AS reply_count
             FROM article_comments AS replies
             WHERE replies.parent_id = comments.id AND replies.deletion IS NULL
         ) AS visible_replies
         WHERE comments.article_id = $1
             AND comments.parent_id IS NULL
             AND (comments.deletion IS NULL OR visible_replies.reply_count > 0)
             AND (comments.created_at, comments.id) < (
                 COALESCE('epoch'::timestamptz + $2 * interval '1 microsecond', 'infinity'),
                 $3
             )
         ORDER BY comments.created_at DESC, comments.id DESC
         LIMIT $4"
    ))
    .bind(article)
    .bind(after.map(|cursor| cursor.created_at_micros))
    .bind(after.map_or(Uuid::max(), |cursor| cursor.id.as_uuid()))
    .bind(limit)
    .fetch_all(connection)
    .await
}

pub(super) async fn list_first_replies(
    connection: &mut PgConnection,
    parents: &[Uuid],
    limit_per_parent: i64,
) -> Result<Vec<CommentRow>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        public_comment_columns!(),
        " FROM unnest($1::uuid[]) AS parents (id)
         CROSS JOIN LATERAL (
             SELECT *
             FROM article_comments
             WHERE parent_id = parents.id AND deletion IS NULL
             ORDER BY created_at, id
             LIMIT $2
         ) AS comments
         JOIN identities ON identities.id = comments.author_identity_id
         ORDER BY comments.parent_id, comments.created_at, comments.id"
    ))
    .bind(parents)
    .bind(limit_per_parent)
    .fetch_all(connection)
    .await
}

pub(super) async fn list_replies(
    connection: &mut PgConnection,
    parent: CommentId,
    after: Option<CommentCursor>,
    limit: i64,
) -> Result<Vec<CommentRow>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        public_comment_columns!(),
        " FROM article_comments AS comments
         JOIN identities ON identities.id = comments.author_identity_id
         WHERE comments.parent_id = $1
             AND comments.deletion IS NULL
             AND (comments.created_at, comments.id) > (
                 COALESCE('epoch'::timestamptz + $2 * interval '1 microsecond', '-infinity'),
                 $3
             )
         ORDER BY comments.created_at, comments.id
         LIMIT $4"
    ))
    .bind(parent)
    .bind(after.map(|cursor| cursor.created_at_micros))
    .bind(after.map_or(Uuid::nil(), |cursor| cursor.id.as_uuid()))
    .bind(limit)
    .fetch_all(connection)
    .await
}

#[derive(sqlx::FromRow)]
pub(super) struct StoredBodyRow {
    pub(super) article_id: ArticleId,
    pub(super) author_identity_id: IdentityId,
    pub(super) body: Option<Json<CommentBody>>,
    pub(super) is_deleted: bool,
}

pub(super) async fn find_stored_body(
    executor: impl PgExecutor<'_>,
    id: CommentId,
) -> Result<Option<StoredBodyRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT article_id, author_identity_id, body, deletion IS NOT NULL AS is_deleted
         FROM article_comments
         WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(executor)
    .await
}

#[derive(sqlx::FromRow)]
pub(super) struct ListedCommentRow {
    pub(super) id: CommentId,
    pub(super) parent_id: Option<CommentId>,
    pub(super) author_id: Uuid,
    pub(super) author_username: String,
    pub(super) created_at: String,
    pub(super) created_at_micros: i64,
    pub(super) edited_at: Option<String>,
    pub(super) state: CommentState,
    pub(super) deletion: Option<CommentDeletion>,
    pub(super) deleted_at: Option<String>,
    pub(super) visible_body: Option<Json<CommentBody>>,
    pub(super) article_id: Uuid,
    pub(super) article_language: String,
    pub(super) article_slug: String,
    pub(super) article_title: String,
    pub(super) article_title_redacted: bool,
    pub(super) article_text_kind: String,
}

impl ListedCommentRow {
    pub(super) fn cursor(&self) -> CommentCursor {
        CommentCursor {
            created_at_micros: self.created_at_micros,
            id: self.id,
        }
    }
}

pub(super) async fn list_comments_for_moderation(
    connection: &mut PgConnection,
    article: Option<ArticleId>,
    filter: &CommentListFilter,
    before: Option<CommentCursor>,
    limit: i64,
) -> Result<Vec<ListedCommentRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT comments.*,
                articles.language AS article_language,
                articles.slug AS article_slug,
                articles.title AS article_title,
                articles.title_redacted AS article_title_redacted,
                articles.text_kind AS article_text_kind
         FROM (
             SELECT comments.id,
                    comments.article_id,
                    comments.parent_id,
                    comments.author_identity_id AS author_id,
                    identities.username AS author_username,
                    to_char(comments.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                        AS created_at,
                    (extract(epoch FROM comments.created_at) * 1000000)::int8 AS created_at_micros,
                    to_char(comments.edited_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                        AS edited_at,
                    CASE
                        WHEN comments.deletion IS NULL THEN 'visible'
                        WHEN comments.body IS NULL THEN 'erased'
                        ELSE 'removed'
                    END AS state,
                    comments.deletion,
                    to_char(comments.deleted_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                        AS deleted_at,
                    CASE WHEN comments.deletion IS NULL THEN comments.body END AS visible_body
             FROM article_comments AS comments
             JOIN identities ON identities.id = comments.author_identity_id
             WHERE ($1::uuid IS NULL OR comments.article_id = $1)
                 AND ($2::uuid IS NULL OR comments.author_identity_id = $2)
                 AND (
                     $3::text IS NULL
                     OR ($3 = 'visible' AND comments.deletion IS NULL)
                     OR ($3 = 'removed' AND comments.deletion IS NOT NULL AND comments.body IS NOT NULL)
                     OR ($3 = 'erased' AND comments.body IS NULL)
                 )
                 AND (comments.created_at, comments.id) < (
                     COALESCE('epoch'::timestamptz + $4 * interval '1 microsecond', 'infinity'),
                     $5
                 )
             ORDER BY comments.created_at DESC, comments.id DESC
             LIMIT $6
         ) AS comments
         JOIN articles ON articles.id = comments.article_id
         ORDER BY comments.created_at_micros DESC, comments.id DESC",
    )
    .bind(article)
    .bind(filter.author)
    .bind(filter.state)
    .bind(before.map(|cursor| cursor.created_at_micros))
    .bind(before.map_or(Uuid::max(), |cursor| cursor.id.as_uuid()))
    .bind(limit)
    .fetch_all(connection)
    .await
}
