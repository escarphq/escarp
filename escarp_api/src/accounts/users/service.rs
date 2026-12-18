// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::PgConnection;

use super::{
    EmailAddress,
    models::UserEmailId,
    repository::{self, InsertUserEmailError},
};
use crate::accounts::{
    DisplayName, IdentityId, IdentityKind, Username,
    identities::repository::{InsertIdentityError, insert_identity},
    profiles::repository::insert_profile,
};

#[derive(Debug)]
pub(crate) struct NewUser {
    pub(crate) username: Username,
    pub(crate) display_name: DisplayName,
    pub(crate) email: EmailAddress,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum CreateUserError {
    #[error("username is already taken")]
    UsernameTaken,
    #[error("email address is already in use")]
    EmailTaken,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

/// Creates the identity, account, profile and primary email of a new,
/// unverified user inside the caller's transaction.
pub(crate) async fn create_user(
    connection: &mut PgConnection,
    new_user: &NewUser,
    verification_period: Duration,
) -> Result<IdentityId, CreateUserError> {
    let id = IdentityId::generate();

    insert_identity(connection, id, IdentityKind::User, &new_user.username)
        .await
        .map_err(|error| match error {
            InsertIdentityError::UsernameTaken => CreateUserError::UsernameTaken,
            InsertIdentityError::Database(error) => CreateUserError::Database(error),
        })?;
    repository::insert_user(connection, id, verification_period).await?;
    insert_profile(connection, id, &new_user.display_name).await?;
    repository::insert_primary_user_email(connection, UserEmailId::generate(), id, &new_user.email)
        .await
        .map_err(|error| match error {
            InsertUserEmailError::EmailTaken => CreateUserError::EmailTaken,
            InsertUserEmailError::Database(error) => CreateUserError::Database(error),
        })?;

    Ok(id)
}
