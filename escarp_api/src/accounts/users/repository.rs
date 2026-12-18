// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::PgConnection;

use super::{EmailAddress, models::UserEmailId};
use crate::{
    accounts::{IdentityId, Username},
    database::violated_unique_constraint,
};

const NORMALIZED_EMAIL_UNIQUE_CONSTRAINT: &str = "user_emails_normalized_address_key";

#[derive(Debug, thiserror::Error)]
pub(super) enum InsertUserEmailError {
    #[error("email address is already in use")]
    EmailTaken,
    #[error(transparent)]
    Database(sqlx::Error),
}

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
) -> Result<(), InsertUserEmailError> {
    sqlx::query(
        "INSERT INTO user_emails (id, user_id, address, normalized_address, is_primary)
         VALUES ($1, $2, $3, $4, true)",
    )
    .bind(id)
    .bind(user_id)
    .bind(email.as_str())
    .bind(email.normalized())
    .execute(connection)
    .await
    .map_err(|error| match violated_unique_constraint(&error) {
        Some(NORMALIZED_EMAIL_UNIQUE_CONSTRAINT) => InsertUserEmailError::EmailTaken,
        _ => InsertUserEmailError::Database(error),
    })?;
    Ok(())
}

/// Deletes unverified accounts past their verification deadline that hold
/// the given username or email address, together with their identities.
///
/// The users rows are locked and re-checked first, so an account that is
/// verified concurrently is never deleted.
pub(crate) async fn reclaim_expired_registrations(
    connection: &mut PgConnection,
    username: &Username,
    email: &EmailAddress,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        "WITH expired AS (
             SELECT users.id
             FROM users
             JOIN identities ON identities.id = users.id
             WHERE users.verification_deadline <= now()
               AND NOT EXISTS (
                   SELECT 1 FROM user_emails
                   WHERE user_emails.user_id = users.id
                     AND user_emails.verified_at IS NOT NULL
               )
               AND (
                   identities.username = $1
                   OR EXISTS (
                       SELECT 1 FROM user_emails
                       WHERE user_emails.user_id = users.id
                         AND user_emails.normalized_address = $2
                   )
               )
             FOR UPDATE OF users
         )
         DELETE FROM identities
         USING expired
         WHERE identities.id = expired.id",
    )
    .bind(username.as_str())
    .bind(email.normalized())
    .execute(connection)
    .await?;
    Ok(result.rows_affected())
}
