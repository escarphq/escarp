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
pub(crate) struct ExportedRestriction {
    #[serde(skip)]
    id: Uuid,
    reason: String,
    created_at: String,
    expires_at: Option<String>,
    ended_at: Option<String>,
}

pub(crate) async fn list_exported_restrictions(
    pool: &PgPool,
    account: IdentityId,
    before: Option<Uuid>,
) -> Result<ExportPage<ExportedRestriction, Uuid>, sqlx::Error> {
    let restrictions = sqlx::query_as(concat!(
        "SELECT id, reason, ",
        utc_timestamp!("created_at"),
        " AS created_at, ",
        utc_timestamp!("expires_at"),
        " AS expires_at, ",
        utc_timestamp!("COALESCE(ended_at, CASE WHEN expires_at <= now() THEN expires_at END)"),
        " AS ended_at
         FROM account_restrictions
         WHERE identity_id = $1 AND id < $2
         ORDER BY id DESC
         LIMIT $3"
    ))
    .bind(account)
    .bind(before.unwrap_or(Uuid::max()))
    .bind(EXPORT_PAGE_SIZE)
    .fetch_all(pool)
    .await?;
    Ok(ExportPage::from_rows(
        restrictions,
        |restriction: &ExportedRestriction| restriction.id,
    ))
}
