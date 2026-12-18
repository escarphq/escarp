// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::PgConnection;

use super::{EmailAddress, models::UserEmailId};
use crate::{accounts::IdentityId, database::violated_unique_constraint};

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
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO users (id) VALUES ($1)")
        .bind(id)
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
