// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::PgPool;

use crate::{accounts::IdentityId, moderation::utc_timestamp};

#[derive(Serialize)]
pub(crate) struct ExportedAccount {
    id: IdentityId,
    pub(crate) username: String,
    created_at: String,
    email_addresses: Vec<ExportedEmailAddress>,
}

#[derive(Serialize, sqlx::FromRow)]
struct ExportedEmailAddress {
    address: String,
    is_primary: bool,
    verified_at: Option<String>,
}

pub(crate) async fn find_exported_account(
    pool: &PgPool,
    account: IdentityId,
) -> Result<Option<ExportedAccount>, sqlx::Error> {
    let mut connection = pool.acquire().await?;
    let found: Option<(String, String)> = sqlx::query_as(concat!(
        "SELECT identities.username, ",
        utc_timestamp!("identities.created_at"),
        " FROM users
         JOIN identities ON identities.id = users.id
         WHERE users.id = $1"
    ))
    .bind(account)
    .fetch_optional(&mut *connection)
    .await?;
    let Some((username, created_at)) = found else {
        return Ok(None);
    };
    let email_addresses = sqlx::query_as(concat!(
        "SELECT address, is_primary, ",
        utc_timestamp!("verified_at"),
        " AS verified_at
         FROM user_emails
         WHERE user_id = $1
         ORDER BY created_at, id"
    ))
    .bind(account)
    .fetch_all(&mut *connection)
    .await?;
    Ok(Some(ExportedAccount {
        id: account,
        username,
        created_at,
        email_addresses,
    }))
}
