// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use super::models::{
    BotCapability, BotCapabilityRequestRow, BotEndedGrantRow, BotGrantRow, BotListFilter,
    BotRequestDecisionRow, BotRow, BotState, BotTokenRow, LockedBot, PrincipalRow,
    PublicationStanding, TokenRevocationReason,
};
use crate::{
    accounts::{IdentityId, sessions::SessionId},
    moderation::utc_timestamp,
};

const OWNER_BOTS_LOCK_NAMESPACE: i32 = 0x626f_7473;
const LISTED_TOKEN_RETENTION_DAYS: i32 = 30;
const MAX_LISTED_TOKENS: i64 = 100;
const TOKEN_USE_RESOLUTION_SECONDS: f64 = 60.0;

macro_rules! token_is_active {
    () => {
        "bot_tokens.revoked_at IS NULL
         AND (bot_tokens.expires_at IS NULL OR bot_tokens.expires_at > now())"
    };
}

macro_rules! token_columns {
    () => {
        concat!(
            "id, name, scopes, last_four, ",
            utc_timestamp!("created_at"),
            " AS created_at, ",
            utc_timestamp!("expires_at"),
            " AS expires_at, COALESCE(expires_at <= now(), false) AS expired, ",
            utc_timestamp!("last_used_at"),
            " AS last_used_at, ",
            utc_timestamp!("revoked_at"),
            " AS revoked_at, revocation_reason"
        )
    };
}

macro_rules! bot_columns {
    () => {
        concat!(
            "bots.id, identities.username, bots.owner_id, owners.username AS owner_username,
             bots.description, bots.source_url, bots.rules_version, ",
            utc_timestamp!("identities.created_at"),
            " AS created_at, ",
            utc_timestamp!("bots.paused_at"),
            " AS paused_at, ",
            utc_timestamp!("bots.disabled_at"),
            " AS disabled_at, bots.disabled_by, disablers.username AS disabled_by_username,
             bots.disabled_reason, ",
            utc_timestamp!("bots.retired_at"),
            " AS retired_at, bots.version,
             (SELECT count(*) FROM bot_tokens
              WHERE bot_tokens.bot_id = bots.id AND ",
            token_is_active!(),
            ") AS active_tokens,
             (SELECT ",
            utc_timestamp!("max(bot_tokens.last_used_at)"),
            " FROM bot_tokens WHERE bot_tokens.bot_id = bots.id) AS last_used_at
             FROM bots
             JOIN identities ON identities.id = bots.id
             JOIN identities AS owners ON owners.id = bots.owner_id
             LEFT JOIN identities AS disablers ON disablers.id = bots.disabled_by"
        )
    };
}

pub(super) async fn find_token_principal(
    executor: impl PgExecutor<'_>,
    token_hash: &[u8; 32],
) -> Result<Option<PrincipalRow>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT bot_tokens.id AS token_id, bots.id AS bot_id, identities.username,
                bots.owner_id, bot_tokens.scopes,
                ARRAY(
                    SELECT capability FROM bot_capability_grants
                    WHERE bot_id = bots.id AND ended_at IS NULL
                    ORDER BY capability
                ) AS grants, ",
        utc_timestamp!("bot_tokens.expires_at"),
        " AS expires_at,
                COALESCE(
                    bot_tokens.last_used_at > now() - make_interval(secs => $2), false
                ) AS used_recently,
                bots.paused_at IS NOT NULL OR bots.disabled_at IS NOT NULL
                    OR bots.retired_at IS NOT NULL AS inactive,
                bots.rules_version
         FROM bot_tokens
         JOIN bots ON bots.id = bot_tokens.bot_id
         JOIN identities ON identities.id = bots.id
         WHERE bot_tokens.token_hash = $1 AND ",
        token_is_active!()
    ))
    .bind(token_hash.as_slice())
    .bind(TOKEN_USE_RESOLUTION_SECONDS)
    .fetch_optional(executor)
    .await
}

pub(super) async fn record_token_use(
    executor: impl PgExecutor<'_>,
    token: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE bot_tokens SET last_used_at = now()
         WHERE id = $1 AND revoked_at IS NULL
           AND (last_used_at IS NULL OR last_used_at <= now() - make_interval(secs => $2))",
    )
    .bind(token)
    .bind(TOKEN_USE_RESOLUTION_SECONDS)
    .execute(executor)
    .await?;
    Ok(())
}

pub(super) async fn share_bot(
    connection: &mut PgConnection,
    bot: IdentityId,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT 1 FROM bots WHERE id = $1 FOR SHARE")
        .bind(bot)
        .fetch_optional(connection)
        .await?;
    Ok(())
}

pub(super) async fn find_publication_standing(
    connection: &mut PgConnection,
    token: Uuid,
    capability: BotCapability,
) -> Result<Option<PublicationStanding>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT bots.paused_at IS NOT NULL OR bots.disabled_at IS NOT NULL
                    OR bots.retired_at IS NOT NULL AS inactive,
                $2 = ANY(bot_tokens.scopes) AS scoped,
                EXISTS (
                    SELECT 1 FROM bot_capability_grants
                    WHERE bot_id = bots.id AND capability = $2 AND ended_at IS NULL
                ) AS granted,
                bots.rules_version
         FROM bot_tokens
         JOIN bots ON bots.id = bot_tokens.bot_id
         WHERE bot_tokens.id = $1 AND ",
        token_is_active!()
    ))
    .bind(token)
    .bind(capability.key())
    .fetch_optional(connection)
    .await
}

pub(super) async fn list_owner_bot_ids(
    executor: impl PgExecutor<'_>,
    owner: IdentityId,
) -> Result<Vec<IdentityId>, sqlx::Error> {
    sqlx::query_scalar("SELECT id FROM bots WHERE owner_id = $1 ORDER BY id")
        .bind(owner)
        .fetch_all(executor)
        .await
}

pub(super) async fn lock_owner_bots(
    connection: &mut PgConnection,
    owner: IdentityId,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1, $2)")
        .bind(OWNER_BOTS_LOCK_NAMESPACE)
        .bind(owner_lock_key(owner))
        .execute(connection)
        .await?;
    Ok(())
}

fn owner_lock_key(owner: IdentityId) -> i32 {
    let (high, low) = owner.as_uuid().as_u64_pair();
    let folded = high ^ low;
    (folded ^ (folded >> 32)) as i32
}

pub(super) async fn count_live_bots(
    connection: &mut PgConnection,
    owner: IdentityId,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT count(*) FROM bots WHERE owner_id = $1 AND retired_at IS NULL")
        .bind(owner)
        .fetch_one(connection)
        .await
}

pub(super) async fn count_recent_bot_creations(
    connection: &mut PgConnection,
    owner: IdentityId,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM bots
         JOIN identities ON identities.id = bots.id
         WHERE bots.owner_id = $1 AND identities.created_at > now() - interval '1 day'",
    )
    .bind(owner)
    .fetch_one(connection)
    .await
}

pub(super) struct NewBotRow<'a> {
    pub(super) id: IdentityId,
    pub(super) owner: IdentityId,
    pub(super) description: &'a str,
    pub(super) source_url: Option<&'a str>,
    pub(super) rules_version: &'a str,
}

pub(super) async fn insert_bot(
    connection: &mut PgConnection,
    bot: &NewBotRow<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO bots (id, owner_id, description, source_url, rules_version)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(bot.id)
    .bind(bot.owner)
    .bind(bot.description)
    .bind(bot.source_url)
    .bind(bot.rules_version)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn find_bot(
    executor: impl PgExecutor<'_>,
    bot: Uuid,
) -> Result<Option<BotRow>, sqlx::Error> {
    sqlx::query_as(concat!("SELECT ", bot_columns!(), " WHERE bots.id = $1"))
        .bind(bot)
        .fetch_optional(executor)
        .await
}

pub(super) async fn list_owner_bots(
    executor: impl PgExecutor<'_>,
    owner: IdentityId,
) -> Result<Vec<BotRow>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        bot_columns!(),
        " WHERE bots.owner_id = $1 ORDER BY bots.id DESC"
    ))
    .bind(owner)
    .fetch_all(executor)
    .await
}

pub(super) async fn list_bots(
    executor: impl PgExecutor<'_>,
    filter: &BotListFilter,
    before: Option<Uuid>,
    limit: i64,
) -> Result<Vec<BotRow>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        bot_columns!(),
        " WHERE ($1::uuid IS NULL OR bots.id < $1)
           AND ($2::text IS NULL OR $2 = CASE
                   WHEN bots.retired_at IS NOT NULL THEN 'retired'
                   WHEN bots.disabled_at IS NOT NULL THEN 'disabled'
                   WHEN bots.paused_at IS NOT NULL THEN 'paused'
                   ELSE 'active'
               END)
           AND ($3::uuid IS NULL OR bots.owner_id = $3)
           AND (NOT $4 OR EXISTS (
                   SELECT 1 FROM bot_capability_requests
                   WHERE bot_capability_requests.bot_id = bots.id
                     AND bot_capability_requests.decided_at IS NULL))
         ORDER BY bots.id DESC
         LIMIT $5"
    ))
    .bind(before)
    .bind(filter.state.map(BotState::key))
    .bind(filter.owner)
    .bind(filter.open_requests)
    .bind(limit)
    .fetch_all(executor)
    .await
}

pub(super) async fn list_last_decisions(
    executor: impl PgExecutor<'_>,
    bots: &[Uuid],
) -> Result<Vec<(Uuid, BotRequestDecisionRow)>, sqlx::Error> {
    let rows: Vec<DecisionWithBot> = sqlx::query_as(concat!(
        "SELECT DISTINCT ON (requests.bot_id, requests.capability)
                requests.bot_id, requests.id, requests.capability, requests.reason, ",
        utc_timestamp!("requests.requested_at"),
        " AS requested_at, requests.decision, ",
        utc_timestamp!("requests.decided_at"),
        " AS decided_at, requests.decided_by, deciders.username AS decided_by_username,
         requests.decision_note AS note
         FROM bot_capability_requests AS requests
         LEFT JOIN identities AS deciders ON deciders.id = requests.decided_by
         WHERE requests.bot_id = ANY($1) AND requests.decided_at IS NOT NULL
         ORDER BY requests.bot_id, requests.capability, requests.decided_at DESC, requests.id DESC"
    ))
    .bind(bots)
    .fetch_all(executor)
    .await?;
    Ok(rows.into_iter().map(DecisionWithBot::split).collect())
}

#[derive(sqlx::FromRow)]
struct DecisionWithBot {
    bot_id: Uuid,
    #[sqlx(flatten)]
    decision: BotRequestDecisionRow,
}

impl DecisionWithBot {
    fn split(self) -> (Uuid, BotRequestDecisionRow) {
        (self.bot_id, self.decision)
    }
}

pub(super) async fn insert_grant(
    connection: &mut PgConnection,
    bot: IdentityId,
    capability: BotCapability,
    actor: IdentityId,
    note: Option<&str>,
) -> Result<bool, sqlx::Error> {
    let inserted = sqlx::query(
        "INSERT INTO bot_capability_grants (id, bot_id, capability, granted_by, note)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (bot_id, capability) WHERE ended_at IS NULL DO NOTHING",
    )
    .bind(Uuid::now_v7())
    .bind(bot)
    .bind(capability.key())
    .bind(actor)
    .bind(note)
    .execute(connection)
    .await?;
    Ok(inserted.rows_affected() > 0)
}

pub(super) async fn end_grant(
    connection: &mut PgConnection,
    bot: IdentityId,
    capability: BotCapability,
    actor: IdentityId,
    note: Option<&str>,
) -> Result<bool, sqlx::Error> {
    let ended = sqlx::query(
        "UPDATE bot_capability_grants SET ended_at = now(), ended_by = $3, end_note = $4
         WHERE bot_id = $1 AND capability = $2 AND ended_at IS NULL",
    )
    .bind(bot)
    .bind(capability.key())
    .bind(actor)
    .bind(note)
    .execute(connection)
    .await?;
    Ok(ended.rows_affected() > 0)
}

pub(super) async fn grant_open_request(
    connection: &mut PgConnection,
    bot: IdentityId,
    capability: BotCapability,
    actor: IdentityId,
    note: Option<&str>,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "UPDATE bot_capability_requests
         SET decided_at = now(), decided_by = $3, decision = 'granted', decision_note = $4
         WHERE bot_id = $1 AND capability = $2 AND decided_at IS NULL
         RETURNING id",
    )
    .bind(bot)
    .bind(capability.key())
    .bind(actor)
    .bind(note)
    .fetch_optional(connection)
    .await
}

pub(super) async fn decline_open_request(
    connection: &mut PgConnection,
    bot: IdentityId,
    request: Uuid,
    actor: IdentityId,
    note: &str,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "UPDATE bot_capability_requests
         SET decided_at = now(), decided_by = $3, decision = 'declined', decision_note = $4
         WHERE id = $2 AND bot_id = $1 AND decided_at IS NULL
         RETURNING capability",
    )
    .bind(bot)
    .bind(request)
    .bind(actor)
    .bind(note)
    .fetch_optional(connection)
    .await
}

pub(super) async fn request_exists(
    connection: &mut PgConnection,
    bot: IdentityId,
    request: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM bot_capability_requests WHERE id = $2 AND bot_id = $1)",
    )
    .bind(bot)
    .bind(request)
    .fetch_one(connection)
    .await
}

pub(super) async fn set_disabled(
    connection: &mut PgConnection,
    bot: IdentityId,
    disablement: Option<(IdentityId, &str)>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE bots
         SET disabled_at = CASE WHEN $2::uuid IS NULL THEN NULL ELSE now() END,
             disabled_by = $2, disabled_reason = $3, version = version + 1
         WHERE id = $1",
    )
    .bind(bot)
    .bind(disablement.map(|(actor, _)| actor))
    .bind(disablement.map(|(_, reason)| reason))
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn list_current_grants(
    executor: impl PgExecutor<'_>,
    bots: &[Uuid],
) -> Result<Vec<(Uuid, BotGrantRow)>, sqlx::Error> {
    let rows: Vec<GrantWithBot> = sqlx::query_as(concat!(
        "SELECT bot_capability_grants.bot_id, bot_capability_grants.capability, ",
        utc_timestamp!("bot_capability_grants.granted_at"),
        " AS granted_at, bot_capability_grants.granted_by,
         granters.username AS granted_by_username, bot_capability_grants.note
         FROM bot_capability_grants
         LEFT JOIN identities AS granters ON granters.id = bot_capability_grants.granted_by
         WHERE bot_capability_grants.bot_id = ANY($1)
           AND bot_capability_grants.ended_at IS NULL
         ORDER BY bot_capability_grants.capability"
    ))
    .bind(bots)
    .fetch_all(executor)
    .await?;
    Ok(rows.into_iter().map(GrantWithBot::split).collect())
}

#[derive(sqlx::FromRow)]
struct GrantWithBot {
    bot_id: Uuid,
    #[sqlx(flatten)]
    grant: BotGrantRow,
}

impl GrantWithBot {
    fn split(self) -> (Uuid, BotGrantRow) {
        (self.bot_id, self.grant)
    }
}

pub(super) async fn list_ended_grants(
    executor: impl PgExecutor<'_>,
    bots: &[Uuid],
) -> Result<Vec<(Uuid, BotEndedGrantRow)>, sqlx::Error> {
    let rows: Vec<EndedGrantWithBot> = sqlx::query_as(concat!(
        "SELECT DISTINCT ON (ended.bot_id, ended.capability)
                ended.bot_id, ended.capability, ",
        utc_timestamp!("ended.granted_at"),
        " AS granted_at, ",
        utc_timestamp!("ended.ended_at"),
        " AS ended_at, ended.ended_by, enders.username AS ended_by_username,
         ended.end_note AS note
         FROM bot_capability_grants AS ended
         LEFT JOIN identities AS enders ON enders.id = ended.ended_by
         WHERE ended.bot_id = ANY($1)
           AND ended.ended_at IS NOT NULL
           AND NOT EXISTS (
               SELECT 1 FROM bot_capability_grants AS current
               WHERE current.bot_id = ended.bot_id
                 AND current.capability = ended.capability
                 AND current.ended_at IS NULL
           )
         ORDER BY ended.bot_id, ended.capability, ended.ended_at DESC, ended.id DESC"
    ))
    .bind(bots)
    .fetch_all(executor)
    .await?;
    Ok(rows.into_iter().map(EndedGrantWithBot::split).collect())
}

#[derive(sqlx::FromRow)]
struct EndedGrantWithBot {
    bot_id: Uuid,
    #[sqlx(flatten)]
    grant: BotEndedGrantRow,
}

impl EndedGrantWithBot {
    fn split(self) -> (Uuid, BotEndedGrantRow) {
        (self.bot_id, self.grant)
    }
}

pub(super) async fn list_open_requests(
    executor: impl PgExecutor<'_>,
    bots: &[Uuid],
) -> Result<Vec<(Uuid, BotCapabilityRequestRow)>, sqlx::Error> {
    let rows: Vec<RequestWithBot> = sqlx::query_as(concat!(
        "SELECT bot_id, id, capability, reason, ",
        utc_timestamp!("requested_at"),
        " AS requested_at
         FROM bot_capability_requests
         WHERE bot_id = ANY($1) AND decided_at IS NULL
         ORDER BY id"
    ))
    .bind(bots)
    .fetch_all(executor)
    .await?;
    Ok(rows.into_iter().map(RequestWithBot::split).collect())
}

#[derive(sqlx::FromRow)]
struct RequestWithBot {
    bot_id: Uuid,
    #[sqlx(flatten)]
    request: BotCapabilityRequestRow,
}

impl RequestWithBot {
    fn split(self) -> (Uuid, BotCapabilityRequestRow) {
        (self.bot_id, self.request)
    }
}

pub(super) async fn lock_bot(
    connection: &mut PgConnection,
    bot: Uuid,
) -> Result<Option<LockedBot>, sqlx::Error> {
    sqlx::query_as(
        "SELECT owner_id, paused_at IS NOT NULL AS paused, disabled_at IS NOT NULL AS disabled,
                retired_at IS NOT NULL AS retired, version, rules_version
         FROM bots WHERE id = $1 FOR UPDATE",
    )
    .bind(bot)
    .fetch_optional(connection)
    .await
}

pub(super) async fn share_confirmed_owner(
    connection: &mut PgConnection,
    owner: IdentityId,
    session: SessionId,
    verified_hash: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query("SELECT 1 FROM users WHERE id = $1 FOR SHARE")
        .bind(owner)
        .fetch_optional(&mut *connection)
        .await?;
    sqlx::query_scalar(
        "SELECT EXISTS (
                SELECT 1 FROM password_credentials
                WHERE user_id = $1 AND password_hash = $2
            ) AND EXISTS (
                SELECT 1 FROM sessions
                WHERE id = $3 AND user_id = $1 AND expires_at > now()
            )",
    )
    .bind(owner)
    .bind(verified_hash)
    .bind(session)
    .fetch_one(connection)
    .await
}

pub(super) async fn find_bot_owner(
    executor: impl PgExecutor<'_>,
    bot: Uuid,
) -> Result<Option<IdentityId>, sqlx::Error> {
    sqlx::query_scalar("SELECT owner_id FROM bots WHERE id = $1")
        .bind(bot)
        .fetch_optional(executor)
        .await
}

pub(super) async fn update_bot_details(
    connection: &mut PgConnection,
    bot: IdentityId,
    description: Option<&str>,
    source_url: Option<Option<&str>>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE bots
         SET description = COALESCE($2, description),
             source_url = CASE WHEN $3 THEN $4 ELSE source_url END,
             version = version + 1
         WHERE id = $1",
    )
    .bind(bot)
    .bind(description)
    .bind(source_url.is_some())
    .bind(source_url.flatten())
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn set_paused(
    connection: &mut PgConnection,
    bot: IdentityId,
    paused: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE bots
         SET paused_at = CASE WHEN $2 THEN COALESCE(paused_at, now()) END,
             version = version + 1
         WHERE id = $1",
    )
    .bind(bot)
    .bind(paused)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn set_rules_version(
    connection: &mut PgConnection,
    bot: IdentityId,
    rules_version: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE bots SET rules_version = $2, version = version + 1 WHERE id = $1")
        .bind(bot)
        .bind(rules_version)
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn retire_bot(
    connection: &mut PgConnection,
    bot: IdentityId,
    actor: Option<IdentityId>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE bots SET retired_at = now(), retired_by = $2, version = version + 1
         WHERE id = $1",
    )
    .bind(bot)
    .bind(actor)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn end_all_grants(
    connection: &mut PgConnection,
    bot: IdentityId,
    actor: Option<IdentityId>,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "UPDATE bot_capability_grants SET ended_at = now(), ended_by = $2
         WHERE bot_id = $1 AND ended_at IS NULL
         RETURNING capability",
    )
    .bind(bot)
    .bind(actor)
    .fetch_all(connection)
    .await
}

pub(super) async fn withdraw_open_requests(
    connection: &mut PgConnection,
    bot: IdentityId,
    actor: Option<IdentityId>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE bot_capability_requests
         SET decided_at = now(), decided_by = $2, decision = 'withdrawn'
         WHERE bot_id = $1 AND decided_at IS NULL",
    )
    .bind(bot)
    .bind(actor)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn count_active_tokens(
    connection: &mut PgConnection,
    bot: IdentityId,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "SELECT count(*) FROM bot_tokens WHERE bot_id = $1 AND ",
        token_is_active!()
    ))
    .bind(bot)
    .fetch_one(connection)
    .await
}

pub(super) async fn count_recent_token_creations(
    connection: &mut PgConnection,
    owner: IdentityId,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM bot_tokens
         JOIN bots ON bots.id = bot_tokens.bot_id
         WHERE bots.owner_id = $1 AND bot_tokens.created_at > now() - interval '1 day'",
    )
    .bind(owner)
    .fetch_one(connection)
    .await
}

pub(super) struct NewTokenRow<'a> {
    pub(super) id: Uuid,
    pub(super) bot: IdentityId,
    pub(super) name: &'a str,
    pub(super) token_hash: &'a [u8],
    pub(super) last_four: &'a str,
    pub(super) scopes: Vec<&'static str>,
    pub(super) created_by: IdentityId,
    pub(super) expires_in_days: Option<i32>,
}

pub(super) async fn insert_token(
    connection: &mut PgConnection,
    token: &NewTokenRow<'_>,
) -> Result<BotTokenRow, sqlx::Error> {
    sqlx::query_as(concat!(
        "INSERT INTO bot_tokens
             (id, bot_id, name, token_hash, last_four, scopes, created_by, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, now() + make_interval(days => $8))
         RETURNING ",
        token_columns!()
    ))
    .bind(token.id)
    .bind(token.bot)
    .bind(token.name)
    .bind(token.token_hash)
    .bind(token.last_four)
    .bind(&token.scopes)
    .bind(token.created_by)
    .bind(token.expires_in_days)
    .fetch_one(connection)
    .await
}

pub(super) async fn list_tokens(
    executor: impl PgExecutor<'_>,
    bot: Uuid,
) -> Result<Vec<BotTokenRow>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        token_columns!(),
        " FROM bot_tokens
         WHERE bot_id = $1
           AND COALESCE(revoked_at, LEAST(expires_at, 'infinity'))
               > now() - make_interval(days => $2)
         ORDER BY id DESC
         LIMIT $3"
    ))
    .bind(bot)
    .bind(LISTED_TOKEN_RETENTION_DAYS)
    .bind(MAX_LISTED_TOKENS)
    .fetch_all(executor)
    .await
}

pub(super) async fn revoke_token(
    connection: &mut PgConnection,
    bot: IdentityId,
    token: Uuid,
    actor: Option<IdentityId>,
    reason: TokenRevocationReason,
) -> Result<Option<bool>, sqlx::Error> {
    sqlx::query_scalar(
        "WITH target AS (
             SELECT id, revoked_at IS NULL AS was_active
             FROM bot_tokens WHERE id = $2 AND bot_id = $1
             FOR UPDATE
         ), revoked AS (
             UPDATE bot_tokens SET revoked_at = now(), revoked_by = $3, revocation_reason = $4
             FROM target
             WHERE bot_tokens.id = target.id AND target.was_active
         )
         SELECT was_active FROM target",
    )
    .bind(bot)
    .bind(token)
    .bind(actor)
    .bind(reason.as_str())
    .fetch_optional(connection)
    .await
}

pub(super) async fn revoke_all_tokens(
    connection: &mut PgConnection,
    bot: IdentityId,
    actor: Option<IdentityId>,
    reason: TokenRevocationReason,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE bot_tokens SET revoked_at = now(), revoked_by = $2, revocation_reason = $3
         WHERE bot_id = $1 AND revoked_at IS NULL",
    )
    .bind(bot)
    .bind(actor)
    .bind(reason.as_str())
    .execute(connection)
    .await?;
    Ok(result.rows_affected())
}

pub(super) async fn has_current_grant(
    connection: &mut PgConnection,
    bot: IdentityId,
    capability: BotCapability,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM bot_capability_grants
             WHERE bot_id = $1 AND capability = $2 AND ended_at IS NULL)",
    )
    .bind(bot)
    .bind(capability.key())
    .fetch_one(connection)
    .await
}

pub(super) async fn insert_capability_request(
    connection: &mut PgConnection,
    bot: IdentityId,
    capability: BotCapability,
    reason: &str,
    requested_by: IdentityId,
) -> Result<Option<BotCapabilityRequestRow>, sqlx::Error> {
    sqlx::query_as(concat!(
        "INSERT INTO bot_capability_requests (id, bot_id, capability, reason, requested_by)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (bot_id, capability) WHERE decided_at IS NULL DO NOTHING
         RETURNING id, capability, reason, ",
        utc_timestamp!("requested_at"),
        " AS requested_at"
    ))
    .bind(Uuid::now_v7())
    .bind(bot)
    .bind(capability.key())
    .bind(reason)
    .bind(requested_by)
    .fetch_optional(connection)
    .await
}

pub(super) async fn find_public_bot(
    executor: impl PgExecutor<'_>,
    bot: IdentityId,
) -> Result<Option<PublicBotRow>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT bots.description, bots.source_url, owners.username AS owner_username, ",
        utc_timestamp!("identities.created_at"),
        " AS created_at,
         bots.paused_at IS NOT NULL AS paused, bots.disabled_at IS NOT NULL AS disabled,
         bots.retired_at IS NOT NULL AS retired,
         ARRAY(SELECT capability FROM bot_capability_grants
               WHERE bot_capability_grants.bot_id = bots.id
                 AND bot_capability_grants.ended_at IS NULL
               ORDER BY capability) AS capabilities
         FROM bots
         JOIN identities ON identities.id = bots.id
         JOIN identities AS owners ON owners.id = bots.owner_id
         WHERE bots.id = $1"
    ))
    .bind(bot)
    .fetch_optional(executor)
    .await
}

#[derive(sqlx::FromRow)]
pub(super) struct PublicBotRow {
    pub(super) description: String,
    pub(super) source_url: Option<String>,
    pub(super) owner_username: String,
    pub(super) created_at: String,
    pub(super) paused: bool,
    pub(super) disabled: bool,
    pub(super) retired: bool,
    pub(super) capabilities: Vec<String>,
}

pub(super) async fn lock_owner_bot_rows(
    connection: &mut PgConnection,
    owner: IdentityId,
) -> Result<Vec<IdentityId>, sqlx::Error> {
    sqlx::query_scalar("SELECT id FROM bots WHERE owner_id = $1 ORDER BY id FOR UPDATE")
        .bind(owner)
        .fetch_all(connection)
        .await
}
