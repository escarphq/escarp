// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use serde_json::value::RawValue;
use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use super::models::{CommentDeletion, CommentId};
use crate::{
    accounts::IdentityId,
    articles::ArticleId,
    moderation::utc_timestamp,
    pagination::{EXPORT_PAGE_SIZE, ExportPage, TimestampCursor},
};

#[derive(Serialize, sqlx::FromRow)]
pub(crate) struct ExportedComment {
    id: CommentId,
    article_id: ArticleId,
    parent_id: Option<CommentId>,
    created_at: String,
    #[serde(skip)]
    created_at_micros: i64,
    edited_at: Option<String>,
    deleted: Option<CommentDeletion>,
    body: Option<Json<Box<RawValue>>>,
}

pub(crate) async fn list_exported_comments(
    pool: &PgPool,
    author: IdentityId,
    before: Option<TimestampCursor>,
) -> Result<ExportPage<ExportedComment, TimestampCursor>, sqlx::Error> {
    let comments = sqlx::query_as(concat!(
        "SELECT id, article_id, parent_id, ",
        utc_timestamp!("created_at"),
        " AS created_at,
                (extract(epoch FROM article_comments.created_at) * 1000000)::int8
                    AS created_at_micros, ",
        utc_timestamp!("edited_at"),
        " AS edited_at,
                deletion AS deleted,
                CASE WHEN deletion IS NULL THEN body END AS body
         FROM article_comments
         WHERE author_identity_id = $1
             AND (article_comments.created_at, id) < (
                 COALESCE('epoch'::timestamptz + $2 * interval '1 microsecond', 'infinity'),
                 $3
             )
         ORDER BY article_comments.created_at DESC, id DESC
         LIMIT $4"
    ))
    .bind(author)
    .bind(before.map(|cursor| cursor.micros))
    .bind(before.map_or(Uuid::max(), |cursor| cursor.id))
    .bind(EXPORT_PAGE_SIZE)
    .fetch_all(pool)
    .await?;
    Ok(ExportPage::from_rows(
        comments,
        |comment: &ExportedComment| TimestampCursor {
            micros: comment.created_at_micros,
            id: comment.id.as_uuid(),
        },
    ))
}
