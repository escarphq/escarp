// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::json;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::{
    models::{Bot, BotCapability, BotListFilter, LockedBot},
    repository,
    service::{BotError, assemble_bots, load_bot, record_bot_event, require_current_rules},
};
use crate::{
    accounts::IdentityId,
    moderation::PageRequest,
    permissions::{Permission, authorize, authorize_in_transaction},
};

pub(crate) struct BotPage {
    pub(crate) bots: Vec<Bot>,
    pub(crate) next_cursor: Option<Uuid>,
}

pub(crate) async fn list_bots(
    pool: &PgPool,
    actor: IdentityId,
    filter: BotListFilter,
    page: PageRequest,
    current_rules: Option<&str>,
) -> Result<BotPage, BotError> {
    authorize(pool, actor, &[Permission::BotsManage]).await?;
    let mut connection = pool.acquire().await?;
    let mut rows =
        repository::list_bots(&mut *connection, &filter, page.before, page.fetch_limit()).await?;
    let next_cursor = page.truncate(&mut rows, |row| row.id.as_uuid());
    Ok(BotPage {
        bots: assemble_bots(&mut connection, rows, current_rules).await?,
        next_cursor,
    })
}

pub(crate) async fn grant_capability(
    pool: &PgPool,
    actor: IdentityId,
    bot: Uuid,
    capability: BotCapability,
    note: Option<&str>,
    current_rules: Option<&str>,
) -> Result<Bot, BotError> {
    let (mut transaction, locked) = begin_moderation(pool, actor, bot).await?;
    if locked.owner_id == actor {
        return Err(BotError::OwnBotGrant);
    }
    if locked.retired {
        return Err(BotError::Retired);
    }
    require_current_rules(&locked, current_rules)?;
    let id = IdentityId::from_uuid(bot);
    if repository::insert_grant(&mut transaction, id, capability, actor, note).await? {
        let request =
            repository::grant_open_request(&mut transaction, id, capability, actor, note).await?;
        record_bot_event(
            &mut transaction,
            Some(actor),
            "bot.capability_granted",
            id,
            json!({ "capability": capability.key(), "request_id": request }),
        )
        .await?;
    }
    finish(transaction, bot, current_rules).await
}

pub(crate) async fn revoke_capability(
    pool: &PgPool,
    actor: IdentityId,
    bot: Uuid,
    capability: BotCapability,
    note: Option<&str>,
    current_rules: Option<&str>,
) -> Result<Bot, BotError> {
    let (mut transaction, _) = begin_moderation(pool, actor, bot).await?;
    let id = IdentityId::from_uuid(bot);
    if repository::end_grant(&mut transaction, id, capability, actor, note).await? {
        record_bot_event(
            &mut transaction,
            Some(actor),
            "bot.capability_revoked",
            id,
            json!({ "capability": capability.key() }),
        )
        .await?;
    }
    finish(transaction, bot, current_rules).await
}

pub(crate) async fn decline_request(
    pool: &PgPool,
    actor: IdentityId,
    bot: Uuid,
    request: Uuid,
    note: &str,
    current_rules: Option<&str>,
) -> Result<Bot, BotError> {
    let (mut transaction, _) = begin_moderation(pool, actor, bot).await?;
    let id = IdentityId::from_uuid(bot);
    let Some(capability) =
        repository::decline_open_request(&mut transaction, id, request, actor, note).await?
    else {
        return Err(
            if repository::request_exists(&mut transaction, id, request).await? {
                BotError::RequestClosed
            } else {
                BotError::NotFound
            },
        );
    };
    record_bot_event(
        &mut transaction,
        Some(actor),
        "bot.capability_request_declined",
        id,
        json!({ "request_id": request, "capability": capability }),
    )
    .await?;
    finish(transaction, bot, current_rules).await
}

pub(crate) async fn disable_bot(
    pool: &PgPool,
    actor: IdentityId,
    bot: Uuid,
    reason: &str,
    current_rules: Option<&str>,
) -> Result<Bot, BotError> {
    let (mut transaction, locked) = begin_moderation(pool, actor, bot).await?;
    if locked.retired {
        return Err(BotError::Retired);
    }
    if !locked.disabled {
        let id = IdentityId::from_uuid(bot);
        repository::set_disabled(&mut transaction, id, Some((actor, reason))).await?;
        record_bot_event(
            &mut transaction,
            Some(actor),
            "bot.disabled",
            id,
            json!({ "owner_id": locked.owner_id }),
        )
        .await?;
    }
    finish(transaction, bot, current_rules).await
}

pub(crate) async fn enable_bot(
    pool: &PgPool,
    actor: IdentityId,
    bot: Uuid,
    current_rules: Option<&str>,
) -> Result<Bot, BotError> {
    let (mut transaction, locked) = begin_moderation(pool, actor, bot).await?;
    if locked.owner_id == actor {
        return Err(BotError::OwnBotEnable);
    }
    if locked.retired {
        return Err(BotError::Retired);
    }
    if locked.disabled {
        let id = IdentityId::from_uuid(bot);
        repository::set_disabled(&mut transaction, id, None).await?;
        record_bot_event(
            &mut transaction,
            Some(actor),
            "bot.enabled",
            id,
            json!({ "owner_id": locked.owner_id }),
        )
        .await?;
    }
    finish(transaction, bot, current_rules).await
}

async fn begin_moderation(
    pool: &PgPool,
    actor: IdentityId,
    bot: Uuid,
) -> Result<(Transaction<'static, Postgres>, LockedBot), BotError> {
    authorize(pool, actor, &[Permission::BotsManage]).await?;
    let mut transaction = pool.begin().await?;
    let locked = repository::lock_bot(&mut transaction, bot)
        .await?
        .ok_or(BotError::NotFound)?;
    authorize_in_transaction(&mut transaction, actor, &[Permission::BotsManage]).await?;
    Ok((transaction, locked))
}

async fn finish(
    mut transaction: Transaction<'static, Postgres>,
    bot: Uuid,
    current_rules: Option<&str>,
) -> Result<Bot, BotError> {
    let changed = load_bot(&mut transaction, bot, current_rules).await?;
    transaction.commit().await?;
    Ok(changed)
}
