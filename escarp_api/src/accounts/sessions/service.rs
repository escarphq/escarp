// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::PgPool;

use super::{
    cookie::SessionCookie,
    models::{AuthenticatedSession, SessionId, SessionSummary, StartedSession},
    repository::{self, NewSessionRow},
    token::SessionToken,
};
use crate::{accounts::IdentityId, config::SessionConfig};

const MAX_REFRESH_INTERVAL: Duration = Duration::from_secs(60);
const MAX_USER_AGENT_CHARACTERS: usize = 256;

#[derive(Debug, Clone)]
pub(crate) struct SessionSettings {
    pub(crate) idle_timeout: Duration,
    pub(crate) lifetime: Duration,
    refresh_interval: Duration,
    pub(crate) max_per_user: i64,
    pub(crate) cookie: SessionCookie,
}

impl SessionSettings {
    pub(crate) fn new(config: &SessionConfig) -> Self {
        Self {
            idle_timeout: config.idle_timeout,
            lifetime: config.lifetime,
            refresh_interval: MAX_REFRESH_INTERVAL.min(config.idle_timeout / 2),
            max_per_user: i64::from(config.max_per_user),
            cookie: SessionCookie::new(config.cookie_secure),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum StartSessionError {
    #[error("the account does not exist")]
    UnknownUser,
    #[error("failed to generate a session token")]
    Random(#[source] getrandom::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub(crate) async fn start_session(
    pool: &PgPool,
    settings: &SessionSettings,
    user_id: IdentityId,
    user_agent: Option<&str>,
    replaced: Option<&SessionToken>,
) -> Result<StartedSession, StartSessionError> {
    let token = SessionToken::generate().map_err(StartSessionError::Random)?;
    let user_agent = user_agent.map(truncate_user_agent);

    let mut transaction = pool.begin().await?;
    if !repository::lock_user(&mut transaction, user_id).await? {
        return Err(StartSessionError::UnknownUser);
    }
    if let Some(replaced) = replaced {
        repository::delete_session_by_token_hash(&mut transaction, &replaced.hash()).await?;
    }
    let id = SessionId::generate();
    let summary = repository::insert_session(
        &mut transaction,
        NewSessionRow {
            id,
            user_id,
            token_hash: &token.hash(),
            user_agent: user_agent.as_deref(),
            idle_timeout: settings.idle_timeout,
            lifetime: settings.lifetime,
        },
    )
    .await?;
    let evicted = repository::delete_sessions_beyond_limit(
        &mut transaction,
        user_id,
        id,
        settings.max_per_user,
    )
    .await?;
    transaction.commit().await?;

    if evicted > 0 {
        tracing::info!(
            identity_id = %user_id.as_uuid(),
            evicted,
            "evicted sessions beyond the per-account limit"
        );
    }
    Ok(StartedSession { token, summary })
}

fn truncate_user_agent(user_agent: &str) -> String {
    user_agent.chars().take(MAX_USER_AGENT_CHARACTERS).collect()
}

pub(crate) async fn authenticate_session(
    pool: &PgPool,
    settings: &SessionSettings,
    token: SessionToken,
) -> Result<Option<AuthenticatedSession>, sqlx::Error> {
    let Some(session) =
        repository::find_active_session(pool, &token.hash(), settings.refresh_interval).await?
    else {
        return Ok(None);
    };
    if session.refresh_due {
        repository::extend_session(pool, session.id, settings.idle_timeout).await?;
    }
    Ok(Some(AuthenticatedSession {
        id: session.id,
        user_id: session.user_id,
        token,
    }))
}

pub(crate) async fn list_sessions(
    pool: &PgPool,
    settings: &SessionSettings,
    user_id: IdentityId,
) -> Result<Vec<SessionSummary>, sqlx::Error> {
    repository::list_active_sessions(pool, user_id, settings.max_per_user).await
}

pub(crate) async fn find_session(
    pool: &PgPool,
    id: SessionId,
) -> Result<Option<SessionSummary>, sqlx::Error> {
    repository::find_active_session_summary(pool, id).await
}

pub(crate) async fn end_session(
    pool: &PgPool,
    session: &AuthenticatedSession,
) -> Result<(), sqlx::Error> {
    repository::delete_user_session(pool, session.user_id, session.id).await?;
    Ok(())
}

pub(crate) async fn revoke_session(
    pool: &PgPool,
    user_id: IdentityId,
    id: SessionId,
) -> Result<bool, sqlx::Error> {
    repository::delete_user_session(pool, user_id, id).await
}

pub(crate) async fn revoke_all_sessions(
    pool: &PgPool,
    user_id: IdentityId,
) -> Result<u64, sqlx::Error> {
    repository::delete_user_sessions(pool, user_id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncates_long_user_agents_by_character() {
        let truncated = truncate_user_agent(&"ü".repeat(300));

        assert_eq!(truncated.chars().count(), MAX_USER_AGENT_CHARACTERS);
    }

    #[test]
    fn refreshes_short_idle_sessions_before_they_expire() {
        let short = SessionSettings::new(&SessionConfig {
            idle_timeout: Duration::from_secs(30),
            ..SessionConfig::default()
        });
        let long = SessionSettings::new(&SessionConfig::default());

        assert_eq!(short.refresh_interval, Duration::from_secs(15));
        assert_eq!(long.refresh_interval, MAX_REFRESH_INTERVAL);
    }
}
