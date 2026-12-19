// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::{PgConnection, PgExecutor, PgPool};

use super::models::{SessionId, SessionSummary};
use crate::accounts::IdentityId;

macro_rules! session_summary_columns {
    () => {
        "id, user_agent,
         to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
         to_char(last_seen_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS last_seen_at,
         to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS expires_at"
    };
}

pub(super) async fn lock_user_with_password(
    connection: &mut PgConnection,
    user_id: IdentityId,
    password_hash: &str,
) -> Result<bool, sqlx::Error> {
    let locked = sqlx::query(
        "SELECT 1 FROM users
         JOIN password_credentials ON password_credentials.user_id = users.id
         WHERE users.id = $1 AND password_credentials.password_hash = $2
         FOR UPDATE OF users",
    )
    .bind(user_id)
    .bind(password_hash)
    .fetch_optional(connection)
    .await?;
    Ok(locked.is_some())
}

pub(super) struct NewSessionRow<'a> {
    pub(super) id: SessionId,
    pub(super) user_id: IdentityId,
    pub(super) token_hash: &'a [u8; 32],
    pub(super) user_agent: Option<&'a str>,
    pub(super) idle_timeout: Duration,
    pub(super) lifetime: Duration,
}

pub(super) async fn insert_session(
    connection: &mut PgConnection,
    session: NewSessionRow<'_>,
) -> Result<SessionSummary, sqlx::Error> {
    sqlx::query_as(concat!(
        "INSERT INTO sessions
             (id, user_id, token_hash, user_agent, expires_at, absolute_expires_at)
         VALUES ($1, $2, $3, $4,
                 now() + make_interval(secs => LEAST($5, $6)),
                 now() + make_interval(secs => $6))
         RETURNING ",
        session_summary_columns!()
    ))
    .bind(session.id)
    .bind(session.user_id)
    .bind(session.token_hash.as_slice())
    .bind(session.user_agent)
    .bind(session.idle_timeout.as_secs_f64())
    .bind(session.lifetime.as_secs_f64())
    .fetch_one(connection)
    .await
}

pub(super) async fn delete_sessions_beyond_limit(
    connection: &mut PgConnection,
    user_id: IdentityId,
    kept: SessionId,
    max_sessions: i64,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        "DELETE FROM sessions
         WHERE id IN (
             SELECT id FROM sessions
             WHERE user_id = $1 AND id <> $2
             ORDER BY last_seen_at DESC, id DESC
             OFFSET $3 - 1
         )",
    )
    .bind(user_id)
    .bind(kept)
    .bind(max_sessions)
    .execute(connection)
    .await?;
    Ok(result.rows_affected())
}

pub(super) async fn delete_session_by_token_hash(
    connection: &mut PgConnection,
    token_hash: &[u8; 32],
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
        .bind(token_hash.as_slice())
        .execute(connection)
        .await?;
    Ok(result.rows_affected())
}

#[derive(sqlx::FromRow)]
pub(super) struct ActiveSession {
    pub(super) id: SessionId,
    pub(super) user_id: IdentityId,
    pub(super) refresh_due: bool,
}

pub(super) async fn find_active_session(
    pool: &PgPool,
    token_hash: &[u8; 32],
    refresh_interval: Duration,
) -> Result<Option<ActiveSession>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, user_id,
                last_seen_at <= now() - make_interval(secs => $2) AS refresh_due
         FROM sessions
         WHERE token_hash = $1 AND expires_at > now()",
    )
    .bind(token_hash.as_slice())
    .bind(refresh_interval.as_secs_f64())
    .fetch_optional(pool)
    .await
}

pub(super) async fn extend_session(
    pool: &PgPool,
    id: SessionId,
    idle_timeout: Duration,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE sessions
         SET last_seen_at = now(),
             expires_at = LEAST(now() + make_interval(secs => $2), absolute_expires_at)
         WHERE id = $1 AND expires_at > now()",
    )
    .bind(id)
    .bind(idle_timeout.as_secs_f64())
    .execute(pool)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub(super) async fn list_active_sessions(
    pool: &PgPool,
    user_id: IdentityId,
    limit: i64,
) -> Result<Vec<SessionSummary>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        session_summary_columns!(),
        " FROM sessions
         WHERE user_id = $1 AND expires_at > now()
         ORDER BY last_seen_at DESC, id DESC
         LIMIT $2"
    ))
    .bind(user_id)
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub(super) async fn find_active_session_summary(
    pool: &PgPool,
    id: SessionId,
) -> Result<Option<SessionSummary>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        session_summary_columns!(),
        " FROM sessions
         WHERE id = $1 AND expires_at > now()"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub(super) async fn delete_user_session(
    pool: &PgPool,
    user_id: IdentityId,
    id: SessionId,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM sessions WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() == 1)
}

pub(super) async fn delete_other_user_sessions(
    executor: impl PgExecutor<'_>,
    user_id: IdentityId,
    kept: SessionId,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query("DELETE FROM sessions WHERE user_id = $1 AND id <> $2")
        .bind(user_id)
        .bind(kept)
        .execute(executor)
        .await?;
    Ok(result.rows_affected())
}

pub(super) async fn delete_user_sessions(
    executor: impl PgExecutor<'_>,
    user_id: IdentityId,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(user_id)
        .execute(executor)
        .await?;
    Ok(result.rows_affected())
}

pub(super) async fn delete_expired_sessions(
    pool: &PgPool,
    batch_size: i64,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        "DELETE FROM sessions
         WHERE id IN (
             SELECT id FROM sessions
             WHERE expires_at <= now()
             LIMIT $1
             FOR UPDATE SKIP LOCKED
         )",
    )
    .bind(batch_size)
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}
