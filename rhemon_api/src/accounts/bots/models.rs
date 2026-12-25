// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use uuid::Uuid;

use crate::{accounts::IdentityId, moderation::ActorReference};

pub(crate) const CURRENT_BOT_RULES_VERSION: Option<&str> = None;

pub(super) fn accepts_current_rules(current_rules: Option<&str>, accepted: &str) -> bool {
    current_rules == Some(accepted)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub enum BotCapability {
    #[serde(rename = "articles.create")]
    ArticlesCreate,
    #[serde(rename = "articles.edit")]
    ArticlesEdit,
}

impl BotCapability {
    pub const ALL: [Self; 2] = [Self::ArticlesCreate, Self::ArticlesEdit];

    pub fn key(self) -> &'static str {
        match self {
            Self::ArticlesCreate => "articles.create",
            Self::ArticlesEdit => "articles.edit",
        }
    }

    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|capability| capability.key() == key)
    }

    pub(super) fn parse_all(keys: &[String]) -> Vec<Self> {
        let mut capabilities: Vec<Self> = keys.iter().filter_map(|key| Self::parse(key)).collect();
        capabilities.sort_unstable();
        capabilities.dedup();
        capabilities
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BotState {
    Active,
    Paused,
    Disabled,
    Retired,
}

impl BotState {
    pub(super) const ALL: [Self; 4] = [Self::Active, Self::Paused, Self::Disabled, Self::Retired];

    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Disabled => "disabled",
            Self::Retired => "retired",
        }
    }

    pub(super) fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.key() == key)
    }

    pub(super) fn of(row: &BotRow) -> Self {
        if row.retired_at.is_some() {
            Self::Retired
        } else if row.disabled_at.is_some() {
            Self::Disabled
        } else if row.paused_at.is_some() {
            Self::Paused
        } else {
            Self::Active
        }
    }
}

#[derive(sqlx::FromRow)]
pub(super) struct BotRow {
    pub(super) id: IdentityId,
    pub(super) username: String,
    pub(super) owner_id: IdentityId,
    pub(super) owner_username: String,
    pub(super) description: String,
    pub(super) source_url: Option<String>,
    pub(super) rules_version: String,
    pub(super) created_at: String,
    pub(super) paused_at: Option<String>,
    pub(super) disabled_at: Option<String>,
    pub(super) disabled_by: Option<Uuid>,
    pub(super) disabled_by_username: Option<String>,
    pub(super) disabled_reason: Option<String>,
    pub(super) retired_at: Option<String>,
    pub(super) version: i64,
    pub(super) active_tokens: i64,
    pub(super) last_used_at: Option<String>,
}

pub(crate) struct BotListFilter {
    pub(crate) state: Option<BotState>,
    pub(crate) open_requests: bool,
    pub(crate) owner: Option<Uuid>,
}

#[derive(sqlx::FromRow)]
pub(super) struct LockedBot {
    pub(super) owner_id: IdentityId,
    pub(super) paused: bool,
    pub(super) disabled: bool,
    pub(super) retired: bool,
    pub(super) version: i64,
    pub(super) rules_version: String,
}

impl LockedBot {
    pub(super) fn state(&self) -> BotState {
        if self.retired {
            BotState::Retired
        } else if self.disabled {
            BotState::Disabled
        } else if self.paused {
            BotState::Paused
        } else {
            BotState::Active
        }
    }
}

#[derive(Debug, Serialize)]
pub struct BotOwner {
    pub id: IdentityId,
    pub username: String,
}

#[derive(Debug, Serialize)]
pub struct BotDisablement {
    pub disabled_at: String,
    pub disabled_by: Option<ActorReference>,
    pub reason: String,
}

#[derive(sqlx::FromRow)]
pub(super) struct BotGrantRow {
    pub(super) capability: String,
    pub(super) granted_at: String,
    pub(super) granted_by: Uuid,
    pub(super) granted_by_username: Option<String>,
    pub(super) note: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BotGrant {
    pub capability: BotCapability,
    pub granted_at: String,
    pub granted_by: Option<ActorReference>,
    pub note: Option<String>,
}

impl BotGrant {
    pub(super) fn from_row(row: BotGrantRow) -> Option<Self> {
        Some(Self {
            capability: BotCapability::parse(&row.capability)?,
            granted_at: row.granted_at,
            granted_by: ActorReference::from_columns(Some(row.granted_by), row.granted_by_username),
            note: row.note,
        })
    }
}

#[derive(sqlx::FromRow)]
pub(super) struct BotEndedGrantRow {
    pub(super) capability: String,
    pub(super) granted_at: String,
    pub(super) ended_at: String,
    pub(super) ended_by: Option<Uuid>,
    pub(super) ended_by_username: Option<String>,
    pub(super) note: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BotEndedGrant {
    pub capability: BotCapability,
    pub granted_at: String,
    pub ended_at: String,
    pub ended_by: Option<ActorReference>,
    pub note: Option<String>,
}

impl BotEndedGrant {
    pub(super) fn from_row(row: BotEndedGrantRow) -> Option<Self> {
        Some(Self {
            capability: BotCapability::parse(&row.capability)?,
            granted_at: row.granted_at,
            ended_at: row.ended_at,
            ended_by: ActorReference::from_columns(row.ended_by, row.ended_by_username),
            note: row.note,
        })
    }
}

#[derive(sqlx::FromRow)]
pub(super) struct BotCapabilityRequestRow {
    pub(super) id: Uuid,
    pub(super) capability: String,
    pub(super) reason: String,
    pub(super) requested_at: String,
}

#[derive(Debug, Serialize)]
pub struct BotCapabilityRequest {
    pub id: Uuid,
    pub capability: BotCapability,
    pub reason: String,
    pub requested_at: String,
}

impl BotCapabilityRequest {
    pub(super) fn from_row(row: BotCapabilityRequestRow) -> Option<Self> {
        Some(Self {
            id: row.id,
            capability: BotCapability::parse(&row.capability)?,
            reason: row.reason,
            requested_at: row.requested_at,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BotRequestOutcome {
    Granted,
    Declined,
    Withdrawn,
}

impl BotRequestOutcome {
    fn parse(key: &str) -> Option<Self> {
        match key {
            "granted" => Some(Self::Granted),
            "declined" => Some(Self::Declined),
            "withdrawn" => Some(Self::Withdrawn),
            _ => None,
        }
    }
}

#[derive(sqlx::FromRow)]
pub(super) struct BotRequestDecisionRow {
    pub(super) id: Uuid,
    pub(super) capability: String,
    pub(super) reason: String,
    pub(super) requested_at: String,
    pub(super) decision: String,
    pub(super) decided_at: String,
    pub(super) decided_by: Option<Uuid>,
    pub(super) decided_by_username: Option<String>,
    pub(super) note: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BotRequestDecision {
    pub id: Uuid,
    pub capability: BotCapability,
    pub reason: String,
    pub requested_at: String,
    pub decision: BotRequestOutcome,
    pub decided_at: String,
    pub decided_by: Option<ActorReference>,
    pub note: Option<String>,
}

impl BotRequestDecision {
    pub(super) fn from_row(row: BotRequestDecisionRow) -> Option<Self> {
        Some(Self {
            id: row.id,
            capability: BotCapability::parse(&row.capability)?,
            reason: row.reason,
            requested_at: row.requested_at,
            decision: BotRequestOutcome::parse(&row.decision)?,
            decided_at: row.decided_at,
            decided_by: ActorReference::from_columns(row.decided_by, row.decided_by_username),
            note: row.note,
        })
    }
}

#[derive(Debug, Serialize)]
pub struct Bot {
    pub id: IdentityId,
    pub username: String,
    pub owner: BotOwner,
    pub description: String,
    pub source_url: Option<String>,
    pub state: BotState,
    pub paused_at: Option<String>,
    pub disabled: Option<BotDisablement>,
    pub retired_at: Option<String>,
    pub capabilities: Vec<BotGrant>,
    pub ended_capabilities: Vec<BotEndedGrant>,
    pub open_requests: Vec<BotCapabilityRequest>,
    pub last_decisions: Vec<BotRequestDecision>,
    pub active_tokens: i64,
    pub last_used_at: Option<String>,
    pub rules_version: String,
    pub rules_accepted: bool,
    pub created_at: String,
    pub version: i64,
}

impl Bot {
    pub(super) fn for_owner(mut self) -> Self {
        if let Some(disabled) = &mut self.disabled {
            disabled.disabled_by = None;
        }
        for grant in &mut self.capabilities {
            grant.granted_by = None;
        }
        for ended in &mut self.ended_capabilities {
            ended.ended_by = None;
        }
        for decision in &mut self.last_decisions {
            decision.decided_by = None;
        }
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BotTokenState {
    Active,
    Expired,
    Revoked,
}

#[derive(Debug, Serialize)]
pub struct BotToken {
    pub id: Uuid,
    pub name: String,
    pub scopes: Vec<BotCapability>,
    pub state: BotTokenState,
    pub last_four: String,
    pub created_at: String,
    pub expires_at: Option<String>,
    pub last_used_at: Option<String>,
    pub revoked_at: Option<String>,
    pub revocation_reason: Option<String>,
}

#[derive(sqlx::FromRow)]
pub(super) struct BotTokenRow {
    pub(super) id: Uuid,
    pub(super) name: String,
    pub(super) scopes: Vec<String>,
    pub(super) last_four: String,
    pub(super) created_at: String,
    pub(super) expires_at: Option<String>,
    pub(super) expired: bool,
    pub(super) last_used_at: Option<String>,
    pub(super) revoked_at: Option<String>,
    pub(super) revocation_reason: Option<String>,
}

impl From<BotTokenRow> for BotToken {
    fn from(row: BotTokenRow) -> Self {
        let state = if row.revoked_at.is_some() {
            BotTokenState::Revoked
        } else if row.expired {
            BotTokenState::Expired
        } else {
            BotTokenState::Active
        };
        Self {
            id: row.id,
            name: row.name,
            scopes: BotCapability::parse_all(&row.scopes),
            state,
            last_four: row.last_four,
            created_at: row.created_at,
            expires_at: row.expires_at,
            last_used_at: row.last_used_at,
            revoked_at: row.revoked_at,
            revocation_reason: row.revocation_reason,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PublicBot {
    pub description: String,
    pub source_url: Option<String>,
    pub owner: PublicBotOwner,
    pub state: BotState,
    pub capabilities: Vec<BotCapability>,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct PublicBotOwner {
    pub username: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TokenRevocationReason {
    Owner,
    Moderation,
    Retired,
    PasswordReset,
    PasswordChange,
}

impl TokenRevocationReason {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Moderation => "moderation",
            Self::Retired => "retired",
            Self::PasswordReset => "password_reset",
            Self::PasswordChange => "password_change",
        }
    }
}

#[derive(sqlx::FromRow)]
pub(super) struct PrincipalRow {
    pub(super) token_id: Uuid,
    pub(super) bot_id: IdentityId,
    pub(super) username: String,
    pub(super) owner_id: IdentityId,
    pub(super) scopes: Vec<String>,
    pub(super) grants: Vec<String>,
    pub(super) expires_at: Option<String>,
    pub(super) used_recently: bool,
    pub(super) inactive: bool,
    pub(super) rules_version: String,
}

#[derive(sqlx::FromRow)]
pub(super) struct PublicationStanding {
    pub(super) inactive: bool,
    pub(super) scoped: bool,
    pub(super) granted: bool,
    pub(super) rules_version: String,
}
