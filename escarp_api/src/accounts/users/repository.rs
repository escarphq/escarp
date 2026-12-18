// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::PgConnection;

use super::{EmailAddress, models::UserEmailId};
use crate::accounts::{IdentityId, Username};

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
