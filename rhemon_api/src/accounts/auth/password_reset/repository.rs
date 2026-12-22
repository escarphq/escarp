// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::accounts::{EmailAddress, IdentityId, Username};
use crate::queues::{AFTER_ONE_FAILED_ATTEMPT, QueueBacklog, queue_backlog_columns};

pub(super) async fn insert_password_reset_request(
    pool: &PgPool,
    email: &EmailAddress,
    request_validity: Duration,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "INSERT INTO password_reset_outbox (user_email_id)
         SELECT user_emails.id
         FROM user_emails
         JOIN users ON users.id = user_emails.user_id
         JOIN password_credentials ON password_credentials.user_id = users.id
         WHERE user_emails.normalized_address = $1
           AND user_emails.verified_at IS NOT NULL
           AND users.verification_deadline IS NULL
         ON CONFLICT (user_email_id) DO UPDATE
         SET attempts = 0, available_at = now(), requested_at = now()
         WHERE password_reset_outbox.requested_at <= now() - make_interval(secs => $2)",
    )
    .bind(email.normalized())
    .bind(request_validity.as_secs_f64())
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}

#[derive(sqlx::FromRow)]
pub(super) struct ClaimedPasswordResetEmail {
    pub(super) user_email_id: Uuid,
    pub(super) user_id: IdentityId,
    pub(super) attempts: i32,
}

pub(super) async fn claim_password_reset_email(
    pool: &PgPool,
    lease: Duration,
    request_validity: Duration,
) -> Result<Option<ClaimedPasswordResetEmail>, sqlx::Error> {
    sqlx::query_as(
        "UPDATE password_reset_outbox
         SET attempts = attempts + 1,
             available_at = now() + make_interval(secs => $1)
         FROM user_emails
         WHERE user_emails.id = password_reset_outbox.user_email_id
           AND password_reset_outbox.user_email_id = (
               SELECT user_email_id FROM password_reset_outbox
               WHERE available_at <= now()
                 AND requested_at > now() - make_interval(secs => $2)
               ORDER BY available_at
               LIMIT 1
               FOR UPDATE SKIP LOCKED
           )
         RETURNING password_reset_outbox.user_email_id, user_emails.user_id,
                   password_reset_outbox.attempts",
    )
    .bind(lease.as_secs_f64())
    .bind(request_validity.as_secs_f64())
    .fetch_optional(pool)
    .await
}

pub(super) async fn complete_password_reset_email(
    pool: &PgPool,
    claimed: &ClaimedPasswordResetEmail,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM password_reset_outbox WHERE user_email_id = $1 AND attempts = $2")
        .bind(claimed.user_email_id)
        .bind(claimed.attempts)
        .execute(pool)
        .await?;
    Ok(())
}

pub(super) async fn retry_password_reset_email(
    pool: &PgPool,
    claimed: &ClaimedPasswordResetEmail,
    delay: Duration,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE password_reset_outbox
         SET available_at = now() + make_interval(secs => $3)
         WHERE user_email_id = $1 AND attempts = $2",
    )
    .bind(claimed.user_email_id)
    .bind(claimed.attempts)
    .bind(delay.as_secs_f64())
    .execute(pool)
    .await?;
    Ok(())
}

pub(super) async fn lock_email_owner(
    connection: &mut PgConnection,
    user_id: IdentityId,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT 1 FROM users WHERE id = $1 FOR SHARE")
        .bind(user_id)
        .fetch_optional(connection)
        .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
pub(super) struct PasswordResetTarget {
    pub(super) address: String,
    pub(super) normalized_address: String,
    pub(super) username: String,
}

pub(super) async fn find_claimed_target(
    connection: &mut PgConnection,
    claimed: &ClaimedPasswordResetEmail,
) -> Result<Option<PasswordResetTarget>, sqlx::Error> {
    sqlx::query_as(
        "SELECT user_emails.address, user_emails.normalized_address, identities.username
         FROM password_reset_outbox
         JOIN user_emails ON user_emails.id = password_reset_outbox.user_email_id
         JOIN identities ON identities.id = user_emails.user_id
         WHERE password_reset_outbox.user_email_id = $1
           AND password_reset_outbox.attempts = $2
           AND user_emails.user_id = $3
           AND user_emails.verified_at IS NOT NULL",
    )
    .bind(claimed.user_email_id)
    .bind(claimed.attempts)
    .bind(claimed.user_id)
    .fetch_optional(connection)
    .await
}

pub(super) async fn count_recent_deliveries(
    connection: &mut PgConnection,
    recipient_hash: &[u8; 32],
    window: Duration,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM password_reset_deliveries
         WHERE recipient_hash = $1
           AND created_at > now() - make_interval(secs => $2)",
    )
    .bind(recipient_hash.as_slice())
    .bind(window.as_secs_f64())
    .fetch_one(connection)
    .await
}

pub(super) async fn record_delivery(
    connection: &mut PgConnection,
    recipient_hash: &[u8; 32],
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO password_reset_deliveries (recipient_hash) VALUES ($1)")
        .bind(recipient_hash.as_slice())
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn insert_password_reset_token(
    connection: &mut PgConnection,
    token_hash: &[u8; 32],
    user_email_id: Uuid,
    validity: Duration,
) -> Result<String, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO password_reset_tokens (token_hash, user_email_id, expires_at)
         VALUES ($1, $2, now() + make_interval(secs => $3))
         RETURNING to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI \"UTC\"')",
    )
    .bind(token_hash.as_slice())
    .bind(user_email_id)
    .bind(validity.as_secs_f64())
    .fetch_one(connection)
    .await
}

pub(super) async fn lock_verified_email_by_username(
    connection: &mut PgConnection,
    username: &Username,
) -> Result<Option<(IdentityId, Uuid)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT users.id, user_emails.id
         FROM identities
         JOIN users ON users.id = identities.id
         JOIN password_credentials ON password_credentials.user_id = users.id
         JOIN user_emails ON user_emails.user_id = users.id
         WHERE identities.username = $1
           AND users.verification_deadline IS NULL
           AND user_emails.verified_at IS NOT NULL
         ORDER BY user_emails.is_primary DESC
         LIMIT 1
         FOR UPDATE OF users",
    )
    .bind(username.as_str())
    .fetch_optional(connection)
    .await
}

pub(super) async fn find_user_state(
    connection: &mut PgConnection,
    username: &Username,
) -> Result<Option<(bool, bool)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT users.verification_deadline IS NULL,
                EXISTS (
                    SELECT 1 FROM password_credentials
                    WHERE password_credentials.user_id = users.id
                )
         FROM users
         JOIN identities ON identities.id = users.id
         WHERE identities.username = $1",
    )
    .bind(username.as_str())
    .fetch_optional(connection)
    .await
}

pub(super) async fn find_password_reset_user(
    pool: &PgPool,
    token_hash: &[u8; 32],
) -> Result<Option<IdentityId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT user_emails.user_id
         FROM password_reset_tokens
         JOIN user_emails ON user_emails.id = password_reset_tokens.user_email_id
         WHERE password_reset_tokens.token_hash = $1
           AND password_reset_tokens.expires_at > now()
           AND user_emails.verified_at IS NOT NULL",
    )
    .bind(token_hash.as_slice())
    .fetch_optional(pool)
    .await
}

pub(super) async fn consume_password_reset_token(
    connection: &mut PgConnection,
    token_hash: &[u8; 32],
    user_id: IdentityId,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "DELETE FROM password_reset_tokens
         USING user_emails
         WHERE password_reset_tokens.token_hash = $1
           AND password_reset_tokens.expires_at > now()
           AND user_emails.id = password_reset_tokens.user_email_id
           AND user_emails.user_id = $2
           AND user_emails.verified_at IS NOT NULL",
    )
    .bind(token_hash.as_slice())
    .bind(user_id)
    .execute(connection)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub(in crate::accounts::auth) async fn invalidate_password_resets(
    connection: &mut PgConnection,
    user_id: IdentityId,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM password_reset_tokens
         USING user_emails
         WHERE user_emails.id = password_reset_tokens.user_email_id
           AND user_emails.user_id = $1",
    )
    .bind(user_id)
    .execute(&mut *connection)
    .await?;
    sqlx::query(
        "DELETE FROM password_reset_outbox
         USING user_emails
         WHERE user_emails.id = password_reset_outbox.user_email_id
           AND user_emails.user_id = $1",
    )
    .bind(user_id)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn delete_expired_password_reset_tokens(
    pool: &PgPool,
    batch_size: i64,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        "DELETE FROM password_reset_tokens
         WHERE token_hash IN (
             SELECT token_hash FROM password_reset_tokens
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

pub(super) async fn delete_expired_password_reset_requests(
    pool: &PgPool,
    request_validity: Duration,
    batch_size: i64,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        "DELETE FROM password_reset_outbox
         WHERE user_email_id IN (
             SELECT user_email_id FROM password_reset_outbox
             WHERE requested_at <= now() - make_interval(secs => $1)
             LIMIT $2
             FOR UPDATE SKIP LOCKED
         )",
    )
    .bind(request_validity.as_secs_f64())
    .bind(batch_size)
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

pub(super) async fn delete_old_password_reset_deliveries(
    pool: &PgPool,
    retention: Duration,
    batch_size: i64,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        "DELETE FROM password_reset_deliveries
         WHERE id IN (
             SELECT id FROM password_reset_deliveries
             WHERE created_at <= now() - make_interval(secs => $1)
             LIMIT $2
             FOR UPDATE SKIP LOCKED
         )",
    )
    .bind(retention.as_secs_f64())
    .bind(batch_size)
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

pub(crate) async fn password_reset_backlog(db: &PgPool) -> Result<QueueBacklog, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        queue_backlog_columns!("available_at"),
        " FROM password_reset_outbox"
    ))
    .bind(AFTER_ONE_FAILED_ATTEMPT)
    .fetch_one(db)
    .await
}
