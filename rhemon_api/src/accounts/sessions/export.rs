// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use super::models::SessionId;
use crate::{
    accounts::IdentityId,
    moderation::utc_timestamp,
    pagination::{EXPORT_PAGE_SIZE, ExportPage},
};

#[derive(Serialize, sqlx::FromRow)]
pub(crate) struct ExportedSession {
    #[serde(skip)]
    id: SessionId,
    user_agent: Option<String>,
    created_at: String,
    last_used_at: String,
    expires_at: String,
}

pub(crate) async fn list_exported_sessions(
    pool: &PgPool,
    account: IdentityId,
    before: Option<SessionId>,
) -> Result<ExportPage<ExportedSession, SessionId>, sqlx::Error> {
    let sessions = sqlx::query_as(concat!(
        "SELECT id, user_agent, ",
        utc_timestamp!("created_at"),
        " AS created_at, ",
        utc_timestamp!("last_seen_at"),
        " AS last_used_at, ",
        utc_timestamp!("expires_at"),
        " AS expires_at
         FROM sessions
         WHERE user_id = $1 AND id < COALESCE($2, $3)
         ORDER BY id DESC
         LIMIT $4"
    ))
    .bind(account)
    .bind(before)
    .bind(Uuid::max())
    .bind(EXPORT_PAGE_SIZE)
    .fetch_all(pool)
    .await?;
    Ok(ExportPage::from_rows(
        sessions,
        |session: &ExportedSession| session.id,
    ))
}
