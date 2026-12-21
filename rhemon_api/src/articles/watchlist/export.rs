// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    accounts::IdentityId,
    articles::ArticleId,
    moderation::utc_timestamp,
    pagination::{EXPORT_PAGE_SIZE, ExportPage, TimestampCursor},
};

#[derive(Serialize, sqlx::FromRow)]
pub(crate) struct ExportedWatch {
    article_id: ArticleId,
    watched_at: String,
    #[serde(skip)]
    watched_at_micros: i64,
}

pub(crate) async fn list_exported_watches(
    pool: &PgPool,
    account: IdentityId,
    before: Option<TimestampCursor>,
) -> Result<ExportPage<ExportedWatch, TimestampCursor>, sqlx::Error> {
    let watches = sqlx::query_as(concat!(
        "SELECT article_id, ",
        utc_timestamp!("created_at"),
        " AS watched_at,
                (extract(epoch FROM created_at) * 1000000)::int8 AS watched_at_micros
         FROM article_watches
         WHERE identity_id = $1
             AND (created_at, article_id) < (
                 COALESCE('epoch'::timestamptz + $2 * interval '1 microsecond', 'infinity'),
                 $3
             )
         ORDER BY created_at DESC, article_id DESC
         LIMIT $4"
    ))
    .bind(account)
    .bind(before.map(|cursor| cursor.micros))
    .bind(before.map_or(Uuid::max(), |cursor| cursor.id))
    .bind(EXPORT_PAGE_SIZE)
    .fetch_all(pool)
    .await?;
    Ok(ExportPage::from_rows(watches, |watch: &ExportedWatch| {
        TimestampCursor {
            micros: watch.watched_at_micros,
            id: watch.article_id.as_uuid(),
        }
    }))
}
