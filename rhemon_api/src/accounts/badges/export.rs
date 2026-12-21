// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    accounts::IdentityId,
    moderation::utc_timestamp,
    pagination::{EXPORT_PAGE_SIZE, ExportPage},
};

#[derive(Serialize, sqlx::FromRow)]
pub(crate) struct ExportedBadge {
    #[serde(skip)]
    id: Uuid,
    badge: String,
    awarded_at: String,
    expires_at: Option<String>,
    ended_at: Option<String>,
}

pub(crate) async fn list_exported_badges(
    pool: &PgPool,
    account: IdentityId,
    before: Option<Uuid>,
) -> Result<ExportPage<ExportedBadge, Uuid>, sqlx::Error> {
    let badges = sqlx::query_as(concat!(
        "SELECT id, badge, ",
        utc_timestamp!("awarded_at"),
        " AS awarded_at, ",
        utc_timestamp!("expires_at"),
        " AS expires_at, ",
        utc_timestamp!("ended_at"),
        " AS ended_at
         FROM identity_badges
         WHERE identity_id = $1 AND id < $2
         ORDER BY id DESC
         LIMIT $3"
    ))
    .bind(account)
    .bind(before.unwrap_or(Uuid::max()))
    .bind(EXPORT_PAGE_SIZE)
    .fetch_all(pool)
    .await?;
    Ok(ExportPage::from_rows(badges, |badge: &ExportedBadge| {
        badge.id
    }))
}
