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
pub(crate) struct ExportedBot {
    id: Uuid,
    username: String,
    description: String,
    source_url: Option<String>,
    rules_version: String,
    rules_accepted_at: String,
    created_at: String,
    paused_at: Option<String>,
    disabled_at: Option<String>,
    disabled_reason: Option<String>,
    retired_at: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
pub(crate) struct ExportedBotToken {
    id: Uuid,
    bot_id: Uuid,
    name: String,
    scopes: Vec<String>,
    last_four: String,
    created_at: String,
    expires_at: Option<String>,
    last_used_at: Option<String>,
    revoked_at: Option<String>,
    revocation_reason: Option<String>,
}

pub(crate) async fn list_exported_bots(
    pool: &PgPool,
    owner: IdentityId,
    before: Option<Uuid>,
) -> Result<ExportPage<ExportedBot, Uuid>, sqlx::Error> {
    let bots = sqlx::query_as(concat!(
        "SELECT bots.id, identities.username, bots.description, bots.source_url,
                bots.rules_version, ",
        utc_timestamp!("bots.rules_accepted_at"),
        " AS rules_accepted_at, ",
        utc_timestamp!("identities.created_at"),
        " AS created_at, ",
        utc_timestamp!("bots.paused_at"),
        " AS paused_at, ",
        utc_timestamp!("bots.disabled_at"),
        " AS disabled_at, bots.disabled_reason, ",
        utc_timestamp!("bots.retired_at"),
        " AS retired_at
         FROM bots
         JOIN identities ON identities.id = bots.id
         WHERE bots.owner_id = $1 AND bots.id < $2
         ORDER BY bots.id DESC
         LIMIT $3"
    ))
    .bind(owner)
    .bind(before.unwrap_or(Uuid::max()))
    .bind(EXPORT_PAGE_SIZE)
    .fetch_all(pool)
    .await?;
    Ok(ExportPage::from_rows(bots, |bot: &ExportedBot| bot.id))
}

#[derive(Serialize, sqlx::FromRow)]
pub(crate) struct ExportedBotCapabilityRequest {
    id: Uuid,
    bot_id: Uuid,
    capability: String,
    reason: String,
    requested_at: String,
    decision: Option<String>,
    decided_at: Option<String>,
    decision_note: Option<String>,
}

pub(crate) async fn list_exported_bot_capability_requests(
    pool: &PgPool,
    owner: IdentityId,
    before: Option<Uuid>,
) -> Result<ExportPage<ExportedBotCapabilityRequest, Uuid>, sqlx::Error> {
    let requests = sqlx::query_as(concat!(
        "SELECT requests.id, requests.bot_id, requests.capability, requests.reason, ",
        utc_timestamp!("requests.requested_at"),
        " AS requested_at, requests.decision, ",
        utc_timestamp!("requests.decided_at"),
        " AS decided_at, requests.decision_note
         FROM bot_capability_requests AS requests
         JOIN bots ON bots.id = requests.bot_id
         WHERE bots.owner_id = $1 AND requests.id < $2
         ORDER BY requests.id DESC
         LIMIT $3"
    ))
    .bind(owner)
    .bind(before.unwrap_or(Uuid::max()))
    .bind(EXPORT_PAGE_SIZE)
    .fetch_all(pool)
    .await?;
    Ok(ExportPage::from_rows(
        requests,
        |request: &ExportedBotCapabilityRequest| request.id,
    ))
}

#[derive(Serialize, sqlx::FromRow)]
pub(crate) struct ExportedBotCapabilityGrant {
    id: Uuid,
    bot_id: Uuid,
    capability: String,
    granted_at: String,
    note: Option<String>,
    ended_at: Option<String>,
    end_note: Option<String>,
}

pub(crate) async fn list_exported_bot_capability_grants(
    pool: &PgPool,
    owner: IdentityId,
    before: Option<Uuid>,
) -> Result<ExportPage<ExportedBotCapabilityGrant, Uuid>, sqlx::Error> {
    let grants = sqlx::query_as(concat!(
        "SELECT grants.id, grants.bot_id, grants.capability, ",
        utc_timestamp!("grants.granted_at"),
        " AS granted_at, grants.note, ",
        utc_timestamp!("grants.ended_at"),
        " AS ended_at, grants.end_note
         FROM bot_capability_grants AS grants
         JOIN bots ON bots.id = grants.bot_id
         WHERE bots.owner_id = $1 AND grants.id < $2
         ORDER BY grants.id DESC
         LIMIT $3"
    ))
    .bind(owner)
    .bind(before.unwrap_or(Uuid::max()))
    .bind(EXPORT_PAGE_SIZE)
    .fetch_all(pool)
    .await?;
    Ok(ExportPage::from_rows(
        grants,
        |grant: &ExportedBotCapabilityGrant| grant.id,
    ))
}

pub(crate) async fn list_exported_bot_tokens(
    pool: &PgPool,
    owner: IdentityId,
    before: Option<Uuid>,
) -> Result<ExportPage<ExportedBotToken, Uuid>, sqlx::Error> {
    let tokens = sqlx::query_as(concat!(
        "SELECT bot_tokens.id, bot_tokens.bot_id, bot_tokens.name, bot_tokens.scopes,
                bot_tokens.last_four, ",
        utc_timestamp!("bot_tokens.created_at"),
        " AS created_at, ",
        utc_timestamp!("bot_tokens.expires_at"),
        " AS expires_at, ",
        utc_timestamp!("bot_tokens.last_used_at"),
        " AS last_used_at, ",
        utc_timestamp!("bot_tokens.revoked_at"),
        " AS revoked_at, bot_tokens.revocation_reason
         FROM bot_tokens
         JOIN bots ON bots.id = bot_tokens.bot_id
         WHERE bots.owner_id = $1 AND bot_tokens.id < $2
         ORDER BY bot_tokens.id DESC
         LIMIT $3"
    ))
    .bind(owner)
    .bind(before.unwrap_or(Uuid::max()))
    .bind(EXPORT_PAGE_SIZE)
    .fetch_all(pool)
    .await?;
    Ok(ExportPage::from_rows(tokens, |token: &ExportedBotToken| {
        token.id
    }))
}
