// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    BotCapability, models::accepts_current_rules, repository, token::hash_presented_token,
};
use crate::{accounts::IdentityId, licences::has_current_consent};

#[derive(Debug, Clone)]
pub struct BotPrincipal {
    pub(crate) bot: IdentityId,
    pub(crate) username: String,
    pub(crate) owner: IdentityId,
    pub(crate) token: Uuid,
    pub(crate) capabilities: Vec<BotCapability>,
    pub(crate) rules_accepted: bool,
    pub(crate) expires_at: Option<String>,
}

impl BotPrincipal {
    pub(crate) fn holds(&self, capability: BotCapability) -> bool {
        self.capabilities.contains(&capability)
    }
}

pub(super) enum TokenAuthentication {
    Authenticated(BotPrincipal),
    Inactive,
    Rejected,
}

pub(super) async fn authenticate_token(
    pool: &PgPool,
    presented: &str,
    current_rules: Option<&str>,
) -> Result<TokenAuthentication, sqlx::Error> {
    let Some(hash) = hash_presented_token(presented) else {
        return Ok(TokenAuthentication::Rejected);
    };
    let Some(row) = repository::find_token_principal(pool, &hash).await? else {
        return Ok(TokenAuthentication::Rejected);
    };
    if row.inactive {
        return Ok(TokenAuthentication::Inactive);
    }
    if !row.used_recently {
        repository::record_token_use(pool, row.token_id).await?;
    }
    let grants = BotCapability::parse_all(&row.grants);
    let capabilities = BotCapability::parse_all(&row.scopes)
        .into_iter()
        .filter(|capability| grants.contains(capability))
        .collect();
    Ok(TokenAuthentication::Authenticated(BotPrincipal {
        bot: row.bot_id,
        username: row.username,
        owner: row.owner_id,
        token: row.token_id,
        capabilities,
        rules_accepted: accepts_current_rules(current_rules, &row.rules_version),
        expires_at: row.expires_at,
    }))
}

#[derive(Debug, thiserror::Error)]
pub enum BotPublicationError {
    #[error("the token is invalid, revoked or expired")]
    InvalidToken,
    #[error("the bot is paused, disabled or retired")]
    Inactive,
    #[error("the token or the bot lacks the capability {}", .0.key())]
    MissingCapability(BotCapability),
    #[error("the owner of the bot must accept the current bot rules first")]
    RulesOutdated,
    #[error("the owner of the bot must confirm the current licence terms first")]
    OwnerConsentRequired,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub(crate) async fn confirm_bot_publication(
    connection: &mut PgConnection,
    principal: &BotPrincipal,
    capability: BotCapability,
    current_rules: Option<&str>,
) -> Result<(), BotPublicationError> {
    repository::share_bot(&mut *connection, principal.bot).await?;
    let standing =
        repository::find_publication_standing(&mut *connection, principal.token, capability)
            .await?
            .ok_or(BotPublicationError::InvalidToken)?;
    if standing.inactive {
        return Err(BotPublicationError::Inactive);
    }
    if !standing.scoped || !standing.granted {
        return Err(BotPublicationError::MissingCapability(capability));
    }
    if !accepts_current_rules(current_rules, &standing.rules_version) {
        return Err(BotPublicationError::RulesOutdated);
    }
    if !has_current_consent(&mut *connection, principal.owner.as_uuid()).await? {
        return Err(BotPublicationError::OwnerConsentRequired);
    }
    Ok(())
}

pub(crate) async fn list_owner_bot_ids(
    connection: &mut PgConnection,
    owner: IdentityId,
) -> Result<Vec<IdentityId>, sqlx::Error> {
    repository::list_owner_bot_ids(connection, owner).await
}
