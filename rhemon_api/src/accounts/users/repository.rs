// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    EmailAddress,
    models::{Account, UserEmailId},
};
use crate::queues::{AFTER_ONE_FAILED_ATTEMPT, QueueBacklog, queue_backlog_columns};
use crate::{
    accounts::{IdentityId, Username},
    database::violated_unique_constraint,
};

const VERIFIED_EMAIL_UNIQUE_INDEX: &str = "user_emails_verified_normalized_address_key";

macro_rules! registration_is_expired {
    () => {
        "(users.verification_deadline <= now()
          AND NOT EXISTS (
              SELECT 1 FROM user_emails
              WHERE user_emails.user_id = users.id
                AND user_emails.verified_at IS NOT NULL
          ))"
    };
}

pub(crate) use registration_is_expired;

pub(super) async fn insert_user(
    connection: &mut PgConnection,
    id: IdentityId,
    verification_period: Duration,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO users (id, verification_deadline)
         VALUES ($1, now() + make_interval(secs => $2))",
    )
    .bind(id)
    .bind(verification_period.as_secs_f64())
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn insert_primary_user_email(
    connection: &mut PgConnection,
    id: UserEmailId,
    user_id: IdentityId,
    email: &EmailAddress,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO user_emails (id, user_id, address, normalized_address, is_primary)
         VALUES ($1, $2, $3, $4, true)",
    )
    .bind(id)
    .bind(user_id)
    .bind(email.as_str())
    .bind(email.normalized())
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn lock_expired_registrations(
    connection: &mut PgConnection,
    username: &Username,
    invitation_holder: Option<IdentityId>,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "SELECT users.id
         FROM users
         JOIN identities ON identities.id = users.id
         WHERE (identities.username = $1 OR identities.id = $2)
           AND ",
        registration_is_expired!(),
        "
         ORDER BY users.id
         FOR UPDATE OF users",
    ))
    .bind(username.as_str())
    .bind(invitation_holder)
    .fetch_all(connection)
    .await
}

pub(super) async fn lock_expired_registration_batch(
    connection: &mut PgConnection,
    batch_size: i64,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "SELECT users.id
         FROM users
         WHERE ",
        registration_is_expired!(),
        "
         ORDER BY users.verification_deadline
         LIMIT $1
         FOR UPDATE OF users SKIP LOCKED",
    ))
    .bind(batch_size)
    .fetch_all(connection)
    .await
}

pub(super) async fn delete_identities(
    connection: &mut PgConnection,
    ids: &[Uuid],
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query("DELETE FROM identities WHERE id = ANY($1)")
        .bind(ids)
        .execute(connection)
        .await?;
    Ok(result.rows_affected())
}

#[derive(sqlx::FromRow)]
pub(super) struct PendingVerificationTarget {
    pub(super) email_id: UserEmailId,
    pub(super) address: String,
    pub(super) normalized_address: String,
    pub(super) username: String,
}

pub(super) async fn lock_pending_verification_target(
    connection: &mut PgConnection,
    user_id: IdentityId,
) -> Result<Option<PendingVerificationTarget>, sqlx::Error> {
    sqlx::query_as(
        "SELECT user_emails.id AS email_id, user_emails.address,
                user_emails.normalized_address, identities.username
         FROM users
         JOIN identities ON identities.id = users.id
         JOIN user_emails ON user_emails.user_id = users.id AND user_emails.is_primary
         WHERE users.id = $1
           AND user_emails.verified_at IS NULL
           AND (users.verification_deadline IS NULL OR users.verification_deadline > now())
         FOR SHARE OF users",
    )
    .bind(user_id)
    .fetch_optional(connection)
    .await
}

pub(crate) async fn lock_recipient(
    connection: &mut PgConnection,
    recipient_hash: &[u8; 32],
) -> Result<(), sqlx::Error> {
    let mut key = [0_u8; 8];
    key.copy_from_slice(&recipient_hash[..8]);
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(i64::from_be_bytes(key))
        .execute(connection)
        .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
pub(super) struct RecentDeliveries {
    pub(super) to_recipient: i64,
    pub(super) to_account: i64,
}

pub(super) async fn count_recent_deliveries(
    connection: &mut PgConnection,
    recipient_hash: &[u8; 32],
    user_id: IdentityId,
    window: Duration,
) -> Result<RecentDeliveries, sqlx::Error> {
    sqlx::query_as(
        "SELECT count(*) FILTER (WHERE recipient_hash = $1) AS to_recipient,
                count(*) FILTER (WHERE user_id = $2) AS to_account
         FROM email_verification_deliveries
         WHERE (recipient_hash = $1 OR user_id = $2)
           AND created_at > now() - make_interval(secs => $3)",
    )
    .bind(recipient_hash.as_slice())
    .bind(user_id)
    .bind(window.as_secs_f64())
    .fetch_one(connection)
    .await
}

pub(super) async fn record_delivery(
    connection: &mut PgConnection,
    recipient_hash: &[u8; 32],
    user_id: IdentityId,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO email_verification_deliveries (recipient_hash, user_id) VALUES ($1, $2)",
    )
    .bind(recipient_hash.as_slice())
    .bind(user_id)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn insert_email_verification_token(
    connection: &mut PgConnection,
    token_hash: &[u8],
    email_id: UserEmailId,
    user_id: IdentityId,
    validity: Duration,
) -> Result<String, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO email_verification_tokens (token_hash, user_email_id, expires_at)
         SELECT $1, $2, LEAST(now() + make_interval(secs => $3), users.verification_deadline)
         FROM users
         WHERE users.id = $4
         RETURNING to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI \"UTC\"')",
    )
    .bind(token_hash)
    .bind(email_id)
    .bind(validity.as_secs_f64())
    .bind(user_id)
    .fetch_one(connection)
    .await
}

pub(super) async fn find_email_verification_target(
    pool: &PgPool,
    token_hash: &[u8],
) -> Result<Option<(IdentityId, UserEmailId)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT user_emails.user_id, user_emails.id
         FROM email_verification_tokens
         JOIN user_emails ON user_emails.id = email_verification_tokens.user_email_id
         WHERE email_verification_tokens.token_hash = $1",
    )
    .bind(token_hash)
    .fetch_optional(pool)
    .await
}

pub(super) async fn lock_unexpired_user(
    connection: &mut PgConnection,
    user_id: IdentityId,
) -> Result<bool, sqlx::Error> {
    let locked = sqlx::query(
        "SELECT 1 FROM users
         WHERE id = $1
           AND (verification_deadline IS NULL OR verification_deadline > now())
         FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(connection)
    .await?;
    Ok(locked.is_some())
}

#[derive(sqlx::FromRow)]
pub(super) struct LockedRegistration {
    pub(super) user_id: IdentityId,
    pub(super) verified: bool,
    pub(super) current: bool,
}

pub(super) async fn lock_registration_by_username(
    connection: &mut PgConnection,
    username: &Username,
) -> Result<Option<LockedRegistration>, sqlx::Error> {
    sqlx::query_as(
        "SELECT users.id AS user_id,
                users.verification_deadline IS NULL AS verified,
                (users.verification_deadline IS NULL
                 OR users.verification_deadline > now()) AS current
         FROM users
         JOIN identities ON identities.id = users.id
         WHERE identities.username = $1
         FOR UPDATE OF users",
    )
    .bind(username.as_str())
    .fetch_optional(connection)
    .await
}

pub(super) async fn find_unverified_primary_email(
    connection: &mut PgConnection,
    user_id: IdentityId,
) -> Result<Option<UserEmailId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT id FROM user_emails
         WHERE user_id = $1 AND is_primary AND verified_at IS NULL",
    )
    .bind(user_id)
    .fetch_optional(connection)
    .await
}

pub(super) async fn consume_email_verification_token(
    connection: &mut PgConnection,
    token_hash: &[u8],
    email_id: UserEmailId,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "DELETE FROM email_verification_tokens
         WHERE token_hash = $1 AND user_email_id = $2 AND expires_at > now()",
    )
    .bind(token_hash)
    .bind(email_id)
    .execute(connection)
    .await?;
    Ok(result.rows_affected() == 1)
}

#[derive(Debug, thiserror::Error)]
pub(super) enum MarkEmailVerifiedError {
    #[error("email address is already verified by another account")]
    AddressTaken,
    #[error(transparent)]
    Database(sqlx::Error),
}

pub(super) async fn mark_email_verified(
    connection: &mut PgConnection,
    email_id: UserEmailId,
    user_id: IdentityId,
) -> Result<bool, MarkEmailVerifiedError> {
    let result = sqlx::query(
        "UPDATE user_emails SET verified_at = now()
         WHERE id = $1 AND user_id = $2 AND verified_at IS NULL",
    )
    .bind(email_id)
    .bind(user_id)
    .execute(&mut *connection)
    .await
    .map_err(|error| match violated_unique_constraint(&error) {
        Some(VERIFIED_EMAIL_UNIQUE_INDEX) => MarkEmailVerifiedError::AddressTaken,
        _ => MarkEmailVerifiedError::Database(error),
    })?;
    Ok(result.rows_affected() == 1)
}

pub(super) async fn finish_user_verification(
    connection: &mut PgConnection,
    user_id: IdentityId,
    email_id: UserEmailId,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE users SET verification_deadline = NULL, updated_at = now() WHERE id = $1")
        .bind(user_id)
        .execute(&mut *connection)
        .await?;
    sqlx::query("DELETE FROM email_verification_tokens WHERE user_email_id = $1")
        .bind(email_id)
        .execute(&mut *connection)
        .await?;
    Ok(())
}

pub(super) async fn insert_verification_email_request(
    connection: &mut PgConnection,
    user_id: IdentityId,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO email_verification_outbox (user_id) VALUES ($1)
         ON CONFLICT (user_id) DO NOTHING",
    )
    .bind(user_id)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn request_pending_verification_email(
    pool: &PgPool,
    username: &Username,
    email: &EmailAddress,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "INSERT INTO email_verification_outbox (user_id)
         SELECT users.id
         FROM users
         JOIN identities ON identities.id = users.id
         JOIN user_emails ON user_emails.user_id = users.id AND user_emails.is_primary
         WHERE identities.username = $1
           AND user_emails.normalized_address = $2
           AND user_emails.verified_at IS NULL
           AND (users.verification_deadline IS NULL OR users.verification_deadline > now())
         FOR SHARE OF users
         ON CONFLICT (user_id) DO NOTHING",
    )
    .bind(username.as_str())
    .bind(email.normalized())
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}

#[derive(sqlx::FromRow)]
pub(super) struct ClaimedVerificationEmail {
    pub(super) user_id: IdentityId,
    pub(super) attempts: i32,
}

pub(super) async fn claim_verification_email(
    pool: &PgPool,
    lease: Duration,
) -> Result<Option<ClaimedVerificationEmail>, sqlx::Error> {
    sqlx::query_as(
        "UPDATE email_verification_outbox
         SET attempts = attempts + 1,
             available_at = now() + make_interval(secs => $1)
         WHERE user_id = (
             SELECT user_id FROM email_verification_outbox
             WHERE available_at <= now()
             ORDER BY available_at
             LIMIT 1
             FOR UPDATE SKIP LOCKED
         )
         RETURNING user_id, attempts",
    )
    .bind(lease.as_secs_f64())
    .fetch_optional(pool)
    .await
}

pub(super) async fn complete_verification_email(
    pool: &PgPool,
    claimed: &ClaimedVerificationEmail,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM email_verification_outbox WHERE user_id = $1 AND attempts = $2")
        .bind(claimed.user_id)
        .bind(claimed.attempts)
        .execute(pool)
        .await?;
    Ok(())
}

pub(super) async fn retry_verification_email(
    pool: &PgPool,
    claimed: &ClaimedVerificationEmail,
    delay: Duration,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE email_verification_outbox
         SET available_at = now() + make_interval(secs => $3)
         WHERE user_id = $1 AND attempts = $2",
    )
    .bind(claimed.user_id)
    .bind(claimed.attempts)
    .bind(delay.as_secs_f64())
    .execute(pool)
    .await?;
    Ok(())
}

pub(super) async fn delete_expired_email_verification_tokens(
    pool: &PgPool,
    batch_size: i64,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        "DELETE FROM email_verification_tokens
         WHERE token_hash IN (
             SELECT token_hash FROM email_verification_tokens
             WHERE expires_at <= now()
             LIMIT $1
         )",
    )
    .bind(batch_size)
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

pub(super) async fn delete_old_email_verification_deliveries(
    pool: &PgPool,
    retention: Duration,
    batch_size: i64,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        "DELETE FROM email_verification_deliveries
         WHERE id IN (
             SELECT id FROM email_verification_deliveries
             WHERE created_at <= now() - make_interval(secs => $1)
             LIMIT $2
         )",
    )
    .bind(retention.as_secs_f64())
    .bind(batch_size)
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

pub(crate) async fn find_account(
    pool: &PgPool,
    user_id: IdentityId,
) -> Result<Option<Account>, sqlx::Error> {
    sqlx::query_as(
        "SELECT identities.id, identities.username, profiles.display_name,
                user_emails.address AS email,
                COALESCE(user_emails.verified_at IS NOT NULL, false) AS email_verified,
                to_char(identities.created_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS registered_at
         FROM users
         JOIN identities ON identities.id = users.id
         JOIN profiles ON profiles.identity_id = users.id
         LEFT JOIN user_emails ON user_emails.user_id = users.id AND user_emails.is_primary
         WHERE users.id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await
}

pub(crate) async fn email_verification_backlog(db: &PgPool) -> Result<QueueBacklog, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        queue_backlog_columns!("available_at"),
        " FROM email_verification_outbox"
    ))
    .bind(AFTER_ONE_FAILED_ATTEMPT)
    .fetch_one(db)
    .await
}
