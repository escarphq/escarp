// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::{PgExecutor, PgPool};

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
    #[error("the account does not exist or its password has changed")]
    StaleCredential,
    #[error("failed to generate a session token")]
    Random(#[source] getrandom::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub(crate) async fn start_session(
    pool: &PgPool,
    settings: &SessionSettings,
    user_id: IdentityId,
    password_hash: &str,
    user_agent: Option<&str>,
    replaced: Option<&SessionToken>,
) -> Result<StartedSession, StartSessionError> {
    let token = SessionToken::generate().map_err(StartSessionError::Random)?;
    let user_agent = user_agent.map(truncate_user_agent);

    let mut transaction = pool.begin().await?;
    if !repository::lock_user_with_password(&mut transaction, user_id, password_hash).await? {
        return Err(StartSessionError::StaleCredential);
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
    if session.refresh_due
        && !repository::extend_session(pool, session.id, settings.idle_timeout).await?
    {
        return Ok(None);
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

pub(crate) async fn revoke_other_sessions(
    executor: impl PgExecutor<'_>,
    user_id: IdentityId,
    kept: SessionId,
) -> Result<u64, sqlx::Error> {
    repository::delete_other_user_sessions(executor, user_id, kept).await
}

pub(crate) async fn revoke_all_sessions(
    executor: impl PgExecutor<'_>,
    user_id: IdentityId,
) -> Result<u64, sqlx::Error> {
    repository::delete_user_sessions(executor, user_id).await
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use super::*;
    use crate::accounts::{PasswordHasher, Registration, register_user};

    const PASSWORD: &str = "correct horse battery staple";
    const RESERVATION_PERIOD: Duration = Duration::from_secs(3600);

    async fn start_refresh_due_session(
        pool: &PgPool,
        settings: &SessionSettings,
    ) -> (StartedSession, IdentityId) {
        let registration =
            Registration::parse("jane", None, "jane@example.com", PASSWORD.to_owned()).unwrap();
        let hasher = PasswordHasher::new(NonZeroUsize::MIN, 1, Duration::from_secs(30));
        let user_id = register_user(pool, &hasher, registration, RESERVATION_PERIOD)
            .await
            .unwrap();
        let password_hash: String =
            sqlx::query_scalar("SELECT password_hash FROM password_credentials WHERE user_id = $1")
                .bind(user_id)
                .fetch_one(pool)
                .await
                .unwrap();
        let started = start_session(pool, settings, user_id, &password_hash, None, None)
            .await
            .unwrap();
        sqlx::query(
            "UPDATE sessions SET last_seen_at = now() - interval '1 hour' WHERE token_hash = $1",
        )
        .bind(started.token.hash().as_slice())
        .execute(pool)
        .await
        .unwrap();
        (started, user_id)
    }

    async fn find_refresh_due_session(
        pool: &PgPool,
        settings: &SessionSettings,
        token: &SessionToken,
    ) -> SessionId {
        let session =
            repository::find_active_session(pool, &token.hash(), settings.refresh_interval)
                .await
                .unwrap()
                .unwrap();
        assert!(session.refresh_due);
        session.id
    }

    #[sqlx::test(migrations = "../migrations")]
    async fn refuses_sessions_for_a_password_that_changed_since_verification(pool: PgPool) {
        let settings = SessionSettings::new(&SessionConfig::default());
        let (_, user_id) = start_refresh_due_session(&pool, &settings).await;

        let stale = start_session(&pool, &settings, user_id, "$argon2id$stale", None, None).await;

        assert!(matches!(stale, Err(StartSessionError::StaleCredential)));
        let sessions: i64 = sqlx::query_scalar("SELECT count(*) FROM sessions")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(sessions, 1);
    }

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

    #[sqlx::test(migrations = "../migrations")]
    async fn refreshing_never_revives_a_session_that_expired_after_lookup(pool: PgPool) {
        let settings = SessionSettings::new(&SessionConfig::default());
        let (started, _) = start_refresh_due_session(&pool, &settings).await;
        let id = find_refresh_due_session(&pool, &settings, &started.token).await;

        sqlx::query("UPDATE sessions SET expires_at = now() - interval '1 second' WHERE id = $1")
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
        let extended = repository::extend_session(&pool, id, settings.idle_timeout)
            .await
            .unwrap();

        assert!(!extended);
        let still_expired: bool =
            sqlx::query_scalar("SELECT expires_at <= now() FROM sessions WHERE id = $1")
                .bind(id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert!(still_expired);
        assert!(
            authenticate_session(&pool, &settings, started.token)
                .await
                .unwrap()
                .is_none()
        );
    }

    #[sqlx::test(migrations = "../migrations")]
    async fn refreshing_never_revives_a_session_revoked_after_lookup(pool: PgPool) {
        let settings = SessionSettings::new(&SessionConfig::default());
        let (started, user_id) = start_refresh_due_session(&pool, &settings).await;
        let id = find_refresh_due_session(&pool, &settings, &started.token).await;

        assert!(revoke_session(&pool, user_id, id).await.unwrap());
        let extended = repository::extend_session(&pool, id, settings.idle_timeout)
            .await
            .unwrap();

        assert!(!extended);
        let remaining: i64 = sqlx::query_scalar("SELECT count(*) FROM sessions")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(remaining, 0);
        assert!(
            authenticate_session(&pool, &settings, started.token)
                .await
                .unwrap()
                .is_none()
        );
    }

    #[sqlx::test(migrations = "../migrations")]
    async fn refreshing_extends_active_sessions_within_their_lifetime(pool: PgPool) {
        let settings = SessionSettings::new(&SessionConfig::default());
        let (started, _) = start_refresh_due_session(&pool, &settings).await;
        sqlx::query(
            "UPDATE sessions SET absolute_expires_at = now() + interval '1 minute',
                                 expires_at = now() + interval '1 minute'",
        )
        .execute(&pool)
        .await
        .unwrap();

        let session = authenticate_session(&pool, &settings, started.token)
            .await
            .unwrap();

        assert!(session.is_some());
        let within_lifetime: bool = sqlx::query_scalar(
            "SELECT expires_at = absolute_expires_at
                    AND last_seen_at > now() - interval '1 minute'
             FROM sessions",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(within_lifetime);
    }
}
