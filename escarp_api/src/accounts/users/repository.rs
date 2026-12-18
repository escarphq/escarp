// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::{PgConnection, PgPool};

use super::{EmailAddress, models::UserEmailId};
use crate::{
    accounts::{IdentityId, Username},
    database::violated_unique_constraint,
};

const VERIFIED_EMAIL_UNIQUE_INDEX: &str = "user_emails_verified_normalized_address_key";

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

// Unverified addresses are not unique. Resolving an account by email address
// must only consider verified rows.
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

// The users row is locked and re-checked before deletion. Verification clears
// the deadline under the same lock, so a verified account is never deleted.
pub(crate) async fn reclaim_expired_registration(
    connection: &mut PgConnection,
    username: &Username,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        "WITH expired AS (
             SELECT users.id
             FROM users
             JOIN identities ON identities.id = users.id
             WHERE identities.username = $1
               AND users.verification_deadline <= now()
               AND NOT EXISTS (
                   SELECT 1 FROM user_emails
                   WHERE user_emails.user_id = users.id
                     AND user_emails.verified_at IS NOT NULL
               )
             FOR UPDATE OF users
         )
         DELETE FROM identities
         USING expired
         WHERE identities.id = expired.id",
    )
    .bind(username.as_str())
    .execute(connection)
    .await?;
    Ok(result.rows_affected())
}

// A token never outlives the reservation of its account.
pub(super) async fn insert_email_verification_token(
    pool: &PgPool,
    token_hash: &[u8],
    user_id: IdentityId,
    validity: Duration,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "INSERT INTO email_verification_tokens (token_hash, user_email_id, expires_at)
         SELECT $1, user_emails.id,
                LEAST(now() + make_interval(secs => $3), users.verification_deadline)
         FROM users
         JOIN user_emails ON user_emails.user_id = users.id AND user_emails.is_primary
         WHERE users.id = $2
           AND user_emails.verified_at IS NULL
           AND (users.verification_deadline IS NULL OR users.verification_deadline > now())",
    )
    .bind(token_hash)
    .bind(user_id)
    .bind(validity.as_secs_f64())
    .execute(pool)
    .await?;
    Ok(result.rows_affected() == 1)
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

// Takes the same lock as reclamation, so the two never overlap.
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
