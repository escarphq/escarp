// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::HashMap;

use serde_json::json;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    models::{
        Bot, BotCapability, BotCapabilityRequest, BotDisablement, BotEndedGrant, BotGrant,
        BotOwner, BotRequestDecision, BotRow, BotState, BotToken, LockedBot, PublicBot,
        PublicBotOwner, TokenRevocationReason, accepts_current_rules,
    },
    repository::{self, NewBotRow, NewTokenRow},
    token::BotTokenSecret,
    validation::{BotChanges, NewBot, NewToken},
};
use crate::{
    accounts::{
        Biography, ContributionError, IdentityId, IdentityKind,
        identities::repository::{InsertIdentityError, insert_identity},
        require_unrestricted,
        sessions::AuthenticatedSession,
    },
    audit::{AuditEvent, record_audit_event},
    moderation::ActorReference,
    permissions::{Permission, RoleError, authorize_in_transaction, holds_permission},
};

const IDENTITY_TARGET: &str = "identity";

#[derive(Debug, Clone, Copy)]
pub struct BotLimits {
    pub bots_per_owner: i64,
    pub bot_creations_per_day: i64,
    pub active_tokens_per_bot: i64,
    pub token_creations_per_day: i64,
}

impl Default for BotLimits {
    fn default() -> Self {
        Self {
            bots_per_owner: 5,
            bot_creations_per_day: 3,
            active_tokens_per_bot: 5,
            token_creations_per_day: 10,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum BotError {
    #[error("the bot does not exist")]
    NotFound,
    #[error("username is already taken")]
    UsernameTaken,
    #[error("an account can have at most {0} bots that are not retired")]
    BotLimitReached(i64),
    #[error("too many bots were created recently, try again later")]
    BotCreationLimitReached,
    #[error("the bot was disabled by the moderation team")]
    Disabled,
    #[error("the bot is retired")]
    Retired,
    #[error("the bot was changed by another request, reload it and try again")]
    VersionConflict,
    #[error("the password or session changed while the request was processed, sign in again")]
    CredentialsChanged,
    #[error("a bot can have at most {0} active tokens")]
    TokenLimitReached(i64),
    #[error("too many tokens were created recently, try again later")]
    TokenCreationLimitReached,
    #[error("the bot already holds this capability")]
    CapabilityAlreadyGranted,
    #[error("a request for this capability is already open")]
    RequestPending,
    #[error("the request was already decided or withdrawn")]
    RequestClosed,
    #[error("moderators cannot grant capabilities to their own bots")]
    OwnBotGrant,
    #[error("moderators cannot enable their own bots")]
    OwnBotEnable,
    #[error("the bot rules are not available yet")]
    RulesUnavailable,
    #[error("the current bot rules must be accepted")]
    RulesNotAccepted,
    #[error("the owner of the bot must accept the current bot rules first")]
    RulesOutdated,
    #[error(transparent)]
    Contribution(#[from] ContributionError),
    #[error(transparent)]
    Authority(#[from] RoleError),
    #[error("could not generate a token")]
    TokenGeneration(#[from] getrandom::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub(crate) struct CreatedToken {
    pub(crate) token: BotToken,
    pub(crate) secret: String,
}

pub(crate) async fn create_bot(
    pool: &PgPool,
    limits: &BotLimits,
    owner: IdentityId,
    bot: NewBot,
) -> Result<Bot, BotError> {
    let mut transaction = pool.begin().await?;
    repository::lock_owner_bots(&mut transaction, owner).await?;
    require_unrestricted(&mut transaction, owner).await?;
    if repository::count_live_bots(&mut transaction, owner).await? >= limits.bots_per_owner {
        return Err(BotError::BotLimitReached(limits.bots_per_owner));
    }
    if repository::count_recent_bot_creations(&mut transaction, owner).await?
        >= limits.bot_creations_per_day
    {
        return Err(BotError::BotCreationLimitReached);
    }

    let id = IdentityId::generate();
    insert_identity(&mut transaction, id, IdentityKind::Bot, &bot.username)
        .await
        .map_err(|error| match error {
            InsertIdentityError::UsernameTaken => BotError::UsernameTaken,
            InsertIdentityError::Database(error) => BotError::Database(error),
        })?;
    repository::insert_bot(
        &mut transaction,
        &NewBotRow {
            id,
            owner,
            description: bot.details.description.as_str(),
            source_url: bot.details.source_url.as_deref(),
            rules_version: &bot.rules_version,
        },
    )
    .await?;
    record_bot_event(
        &mut transaction,
        Some(owner),
        "bot.created",
        id,
        json!({ "owner_id": owner, "rules_version": bot.rules_version }),
    )
    .await?;
    let created = load_bot(&mut transaction, id.as_uuid(), Some(&bot.rules_version)).await?;
    transaction.commit().await?;
    Ok(created.for_owner())
}

pub(crate) async fn list_own_bots(
    pool: &PgPool,
    owner: IdentityId,
    current_rules: Option<&str>,
) -> Result<Vec<Bot>, BotError> {
    let mut connection = pool.acquire().await?;
    let rows = repository::list_owner_bots(&mut *connection, owner).await?;
    Ok(assemble_bots(&mut connection, rows, current_rules)
        .await?
        .into_iter()
        .map(Bot::for_owner)
        .collect())
}

pub(crate) async fn find_bot_for_viewer(
    pool: &PgPool,
    viewer: IdentityId,
    bot: Uuid,
    current_rules: Option<&str>,
) -> Result<Bot, BotError> {
    let mut connection = pool.acquire().await?;
    let owner = repository::find_bot_owner(&mut *connection, bot)
        .await?
        .ok_or(BotError::NotFound)?;
    let moderator = holds_permission(&mut *connection, viewer, Permission::BotsManage).await?;
    if owner != viewer && !moderator {
        return Err(BotError::NotFound);
    }
    let found = load_bot(&mut connection, bot, current_rules).await?;
    Ok(if moderator { found } else { found.for_owner() })
}

pub(crate) async fn update_bot(
    pool: &PgPool,
    owner: IdentityId,
    bot: Uuid,
    changes: BotChanges,
    version: i64,
    current_rules: Option<&str>,
) -> Result<Bot, BotError> {
    let mut transaction = pool.begin().await?;
    let (id, locked) = lock_own_bot(&mut transaction, owner, bot).await?;
    require_unrestricted(&mut transaction, owner).await?;
    if locked.retired {
        return Err(BotError::Retired);
    }
    if locked.version != version {
        return Err(BotError::VersionConflict);
    }
    repository::update_bot_details(
        &mut transaction,
        id,
        changes.description.as_ref().map(Biography::as_str),
        changes.source_url.as_ref().map(Option::as_deref),
    )
    .await?;
    let updated = load_bot(&mut transaction, bot, current_rules).await?;
    transaction.commit().await?;
    Ok(updated.for_owner())
}

pub(crate) async fn set_bot_paused(
    pool: &PgPool,
    owner: IdentityId,
    bot: Uuid,
    paused: bool,
    current_rules: Option<&str>,
) -> Result<Bot, BotError> {
    let mut transaction = pool.begin().await?;
    let (id, locked) = lock_own_bot(&mut transaction, owner, bot).await?;
    if locked.retired {
        return Err(BotError::Retired);
    }
    if !paused {
        require_unrestricted(&mut transaction, owner).await?;
    }
    if locked.paused != paused {
        repository::set_paused(&mut transaction, id, paused).await?;
    }
    let changed = load_bot(&mut transaction, bot, current_rules).await?;
    transaction.commit().await?;
    Ok(changed.for_owner())
}

pub(crate) async fn accept_bot_rules(
    pool: &PgPool,
    owner: IdentityId,
    bot: Uuid,
    accepted_rules: &str,
    current_rules: Option<&str>,
) -> Result<Bot, BotError> {
    let mut transaction = pool.begin().await?;
    let (id, locked) = lock_own_bot(&mut transaction, owner, bot).await?;
    require_unrestricted(&mut transaction, owner).await?;
    if locked.retired {
        return Err(BotError::Retired);
    }
    let current_rules = current_rules.ok_or(BotError::RulesUnavailable)?;
    if accepted_rules != current_rules {
        return Err(BotError::RulesNotAccepted);
    }
    if locked.rules_version != current_rules {
        repository::set_rules_version(&mut transaction, id, current_rules).await?;
        record_bot_event(
            &mut transaction,
            Some(owner),
            "bot.rules_accepted",
            id,
            json!({
                "owner_id": owner,
                "rules_version": current_rules,
                "previous_rules_version": locked.rules_version,
            }),
        )
        .await?;
    }
    let accepted = load_bot(&mut transaction, bot, Some(current_rules)).await?;
    transaction.commit().await?;
    Ok(accepted.for_owner())
}

pub(crate) async fn retire_bot(
    pool: &PgPool,
    actor: IdentityId,
    bot: Uuid,
    current_rules: Option<&str>,
) -> Result<Bot, BotError> {
    let owner = find_actionable_bot_owner(pool, actor, bot).await?;
    let mut transaction = pool.begin().await?;
    repository::lock_owner_bots(&mut transaction, owner).await?;
    let locked = repository::lock_bot(&mut transaction, bot)
        .await?
        .ok_or(BotError::NotFound)?;
    let id = IdentityId::from_uuid(bot);
    if locked.owner_id != actor && !moderates_bots(&mut transaction, actor).await? {
        return Err(BotError::NotFound);
    }
    if locked.retired {
        return Err(BotError::Retired);
    }

    repository::retire_bot(&mut transaction, id, Some(actor)).await?;
    let revoked = repository::revoke_all_tokens(
        &mut transaction,
        id,
        Some(actor),
        TokenRevocationReason::Retired,
    )
    .await?;
    let ended = repository::end_all_grants(&mut transaction, id, Some(actor)).await?;
    repository::withdraw_open_requests(&mut transaction, id, Some(actor)).await?;
    record_bot_event(
        &mut transaction,
        Some(actor),
        "bot.retired",
        id,
        json!({
            "owner_id": locked.owner_id,
            "revoked_tokens": revoked,
            "ended_capabilities": ended,
        }),
    )
    .await?;
    let retired = load_bot(&mut transaction, bot, current_rules).await?;
    transaction.commit().await?;
    Ok(if locked.owner_id == actor {
        retired.for_owner()
    } else {
        retired
    })
}

pub(crate) async fn create_token(
    pool: &PgPool,
    limits: &BotLimits,
    session: &AuthenticatedSession,
    verified_hash: &str,
    bot: Uuid,
    token: NewToken,
    current_rules: Option<&str>,
) -> Result<CreatedToken, BotError> {
    let owner = session.user_id;
    let mut transaction = pool.begin().await?;
    if !repository::share_confirmed_owner(&mut transaction, owner, session.id, verified_hash)
        .await?
    {
        return Err(BotError::CredentialsChanged);
    }
    repository::lock_owner_bots(&mut transaction, owner).await?;
    let (id, locked) = lock_own_bot(&mut transaction, owner, bot).await?;
    require_unrestricted(&mut transaction, owner).await?;
    match locked.state() {
        BotState::Retired => return Err(BotError::Retired),
        BotState::Disabled => return Err(BotError::Disabled),
        BotState::Active | BotState::Paused => {}
    }
    require_current_rules(&locked, current_rules)?;
    if repository::count_active_tokens(&mut transaction, id).await? >= limits.active_tokens_per_bot
    {
        return Err(BotError::TokenLimitReached(limits.active_tokens_per_bot));
    }
    if repository::count_recent_token_creations(&mut transaction, owner).await?
        >= limits.token_creations_per_day
    {
        return Err(BotError::TokenCreationLimitReached);
    }

    let secret = BotTokenSecret::generate()?;
    let hash = secret.hash();
    let row = repository::insert_token(
        &mut transaction,
        &NewTokenRow {
            id: Uuid::now_v7(),
            bot: id,
            name: &token.name,
            token_hash: &hash,
            last_four: secret.last_four(),
            scopes: token.scopes.iter().map(|scope| scope.key()).collect(),
            created_by: owner,
            expires_in_days: token.expires_in_days,
        },
    )
    .await?;
    let created = BotToken::from(row);
    record_bot_event(
        &mut transaction,
        Some(owner),
        "bot.token_created",
        id,
        json!({
            "token_id": created.id,
            "scopes": created.scopes,
            "expires_at": created.expires_at,
        }),
    )
    .await?;
    transaction.commit().await?;
    Ok(CreatedToken {
        token: created,
        secret: secret.into_string(),
    })
}

pub(crate) async fn list_tokens(
    pool: &PgPool,
    owner: IdentityId,
    bot: Uuid,
) -> Result<Vec<BotToken>, BotError> {
    let mut connection = pool.acquire().await?;
    if repository::find_bot_owner(&mut *connection, bot).await? != Some(owner) {
        return Err(BotError::NotFound);
    }
    let rows = repository::list_tokens(&mut *connection, bot).await?;
    Ok(rows.into_iter().map(BotToken::from).collect())
}

pub(crate) async fn revoke_token(
    pool: &PgPool,
    owner: IdentityId,
    bot: Uuid,
    token: Uuid,
) -> Result<(), BotError> {
    let mut transaction = pool.begin().await?;
    let (id, _) = lock_own_bot(&mut transaction, owner, bot).await?;
    let revoked = repository::revoke_token(
        &mut transaction,
        id,
        token,
        Some(owner),
        TokenRevocationReason::Owner,
    )
    .await?
    .ok_or(BotError::NotFound)?;
    if revoked {
        record_bot_event(
            &mut transaction,
            Some(owner),
            "bot.token_revoked",
            id,
            json!({ "token_id": token, "reason": TokenRevocationReason::Owner.as_str() }),
        )
        .await?;
    }
    transaction.commit().await?;
    Ok(())
}

pub(crate) async fn revoke_all_bot_tokens(
    pool: &PgPool,
    actor: IdentityId,
    bot: Uuid,
) -> Result<u64, BotError> {
    find_actionable_bot_owner(pool, actor, bot).await?;
    let mut transaction = pool.begin().await?;
    let locked = repository::lock_bot(&mut transaction, bot)
        .await?
        .ok_or(BotError::NotFound)?;
    let reason = if locked.owner_id == actor {
        TokenRevocationReason::Owner
    } else if moderates_bots(&mut transaction, actor).await? {
        TokenRevocationReason::Moderation
    } else {
        return Err(BotError::NotFound);
    };
    let id = IdentityId::from_uuid(bot);
    let revoked = repository::revoke_all_tokens(&mut transaction, id, Some(actor), reason).await?;
    if revoked > 0 {
        record_bot_event(
            &mut transaction,
            Some(actor),
            "bot.tokens_revoked",
            id,
            json!({ "count": revoked, "reason": reason.as_str() }),
        )
        .await?;
    }
    transaction.commit().await?;
    Ok(revoked)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OwnerCredentialChange {
    PasswordReset,
    PasswordChange,
}

pub(crate) async fn revoke_owner_bot_tokens(
    connection: &mut PgConnection,
    owner: IdentityId,
    actor: Option<IdentityId>,
    change: OwnerCredentialChange,
) -> Result<u64, sqlx::Error> {
    let reason = match change {
        OwnerCredentialChange::PasswordReset => TokenRevocationReason::PasswordReset,
        OwnerCredentialChange::PasswordChange => TokenRevocationReason::PasswordChange,
    };
    let mut total = 0;
    for bot in repository::lock_owner_bot_rows(connection, owner).await? {
        let revoked = repository::revoke_all_tokens(connection, bot, actor, reason).await?;
        if revoked > 0 {
            record_bot_event(
                connection,
                actor,
                "bot.tokens_revoked",
                bot,
                json!({ "count": revoked, "reason": reason.as_str() }),
            )
            .await?;
        }
        total += revoked;
    }
    Ok(total)
}

pub(crate) async fn request_capability(
    pool: &PgPool,
    owner: IdentityId,
    bot: Uuid,
    capability: BotCapability,
    reason: &str,
    current_rules: Option<&str>,
) -> Result<BotCapabilityRequest, BotError> {
    let mut transaction = pool.begin().await?;
    let (id, locked) = lock_own_bot(&mut transaction, owner, bot).await?;
    require_unrestricted(&mut transaction, owner).await?;
    match locked.state() {
        BotState::Retired => return Err(BotError::Retired),
        BotState::Disabled => return Err(BotError::Disabled),
        BotState::Active | BotState::Paused => {}
    }
    require_current_rules(&locked, current_rules)?;
    if repository::has_current_grant(&mut transaction, id, capability).await? {
        return Err(BotError::CapabilityAlreadyGranted);
    }
    let request =
        repository::insert_capability_request(&mut transaction, id, capability, reason, owner)
            .await?
            .and_then(BotCapabilityRequest::from_row)
            .ok_or(BotError::RequestPending)?;
    transaction.commit().await?;
    Ok(request)
}

pub(crate) async fn find_public_bot(
    connection: &mut PgConnection,
    bot: IdentityId,
) -> Result<Option<PublicBot>, sqlx::Error> {
    let Some(row) = repository::find_public_bot(connection, bot).await? else {
        return Ok(None);
    };
    let state = if row.retired {
        BotState::Retired
    } else if row.disabled {
        BotState::Disabled
    } else if row.paused {
        BotState::Paused
    } else {
        BotState::Active
    };
    Ok(Some(PublicBot {
        description: row.description,
        source_url: row.source_url,
        owner: PublicBotOwner {
            username: row.owner_username,
        },
        state,
        capabilities: BotCapability::parse_all(&row.capabilities),
        created_at: row.created_at,
    }))
}

async fn find_actionable_bot_owner(
    pool: &PgPool,
    actor: IdentityId,
    bot: Uuid,
) -> Result<IdentityId, BotError> {
    let owner = repository::find_bot_owner(pool, bot)
        .await?
        .ok_or(BotError::NotFound)?;
    if owner != actor && !holds_permission(pool, actor, Permission::BotsManage).await? {
        return Err(BotError::NotFound);
    }
    Ok(owner)
}

async fn moderates_bots(
    connection: &mut PgConnection,
    actor: IdentityId,
) -> Result<bool, BotError> {
    match authorize_in_transaction(connection, actor, &[Permission::BotsManage]).await {
        Ok(()) => Ok(true),
        Err(RoleError::PermissionDenied) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

pub(super) fn require_current_rules(
    locked: &LockedBot,
    current_rules: Option<&str>,
) -> Result<(), BotError> {
    if accepts_current_rules(current_rules, &locked.rules_version) {
        Ok(())
    } else {
        Err(BotError::RulesOutdated)
    }
}

async fn lock_own_bot(
    connection: &mut PgConnection,
    owner: IdentityId,
    bot: Uuid,
) -> Result<(IdentityId, LockedBot), BotError> {
    let locked = repository::lock_bot(connection, bot)
        .await?
        .filter(|locked| locked.owner_id == owner)
        .ok_or(BotError::NotFound)?;
    Ok((IdentityId::from_uuid(bot), locked))
}

pub(super) async fn load_bot(
    connection: &mut PgConnection,
    bot: Uuid,
    current_rules: Option<&str>,
) -> Result<Bot, BotError> {
    let row = repository::find_bot(&mut *connection, bot)
        .await?
        .ok_or(BotError::NotFound)?;
    assemble_bots(connection, vec![row], current_rules)
        .await?
        .pop()
        .ok_or(BotError::NotFound)
}

pub(super) async fn assemble_bots(
    connection: &mut PgConnection,
    rows: Vec<BotRow>,
    current_rules: Option<&str>,
) -> Result<Vec<Bot>, sqlx::Error> {
    let ids: Vec<Uuid> = rows.iter().map(|row| row.id.as_uuid()).collect();
    let mut grants: HashMap<Uuid, Vec<BotGrant>> = HashMap::new();
    for (bot, grant) in repository::list_current_grants(&mut *connection, &ids).await? {
        if let Some(grant) = BotGrant::from_row(grant) {
            grants.entry(bot).or_default().push(grant);
        }
    }
    let mut ended_grants: HashMap<Uuid, Vec<BotEndedGrant>> = HashMap::new();
    for (bot, grant) in repository::list_ended_grants(&mut *connection, &ids).await? {
        if let Some(grant) = BotEndedGrant::from_row(grant) {
            ended_grants.entry(bot).or_default().push(grant);
        }
    }
    let mut requests: HashMap<Uuid, Vec<BotCapabilityRequest>> = HashMap::new();
    for (bot, request) in repository::list_open_requests(&mut *connection, &ids).await? {
        if let Some(request) = BotCapabilityRequest::from_row(request) {
            requests.entry(bot).or_default().push(request);
        }
    }
    let mut decisions: HashMap<Uuid, Vec<BotRequestDecision>> = HashMap::new();
    for (bot, decision) in repository::list_last_decisions(&mut *connection, &ids).await? {
        if let Some(decision) = BotRequestDecision::from_row(decision) {
            decisions.entry(bot).or_default().push(decision);
        }
    }
    Ok(rows
        .into_iter()
        .map(|row| {
            let id = row.id.as_uuid();
            let state = BotState::of(&row);
            let disabled = row
                .disabled_at
                .zip(row.disabled_reason)
                .map(|(disabled_at, reason)| BotDisablement {
                    disabled_at,
                    disabled_by: ActorReference::from_columns(
                        row.disabled_by,
                        row.disabled_by_username,
                    ),
                    reason,
                });
            Bot {
                id: row.id,
                username: row.username,
                owner: BotOwner {
                    id: row.owner_id,
                    username: row.owner_username,
                },
                description: row.description,
                source_url: row.source_url,
                state,
                paused_at: row.paused_at,
                disabled,
                retired_at: row.retired_at,
                capabilities: grants.remove(&id).unwrap_or_default(),
                ended_capabilities: ended_grants.remove(&id).unwrap_or_default(),
                open_requests: requests.remove(&id).unwrap_or_default(),
                last_decisions: decisions.remove(&id).unwrap_or_default(),
                active_tokens: row.active_tokens,
                last_used_at: row.last_used_at,
                rules_accepted: accepts_current_rules(current_rules, &row.rules_version),
                rules_version: row.rules_version,
                created_at: row.created_at,
                version: row.version,
            }
        })
        .collect())
}

pub(super) async fn record_bot_event(
    connection: &mut PgConnection,
    actor: Option<IdentityId>,
    action: &'static str,
    bot: IdentityId,
    details: serde_json::Value,
) -> Result<(), sqlx::Error> {
    record_audit_event(
        connection,
        AuditEvent {
            actor,
            action,
            target_type: IDENTITY_TARGET,
            target_id: bot.as_uuid(),
            details,
        },
    )
    .await
}
