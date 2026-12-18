// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::PgPool;

use super::{
    EmailAddress, UserEmailId,
    repository::{self, InsertUserEmailError},
};
use crate::{
    identities::{
        IdentityId, IdentityKind, Username,
        repository::{InsertIdentityError, insert_identity},
    },
    profiles::{DisplayName, repository::insert_profile},
};

#[derive(Debug)]
pub struct NewUser {
    pub username: Username,
    pub display_name: DisplayName,
    pub email: EmailAddress,
}

#[derive(Debug, thiserror::Error)]
pub enum CreateUserError {
    #[error("username is already taken")]
    UsernameTaken,
    #[error("email address is already in use")]
    EmailTaken,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

/// Creates the identity, account, profile and primary email of a new user
/// in one transaction.
pub async fn create_user(pool: &PgPool, new_user: &NewUser) -> Result<IdentityId, CreateUserError> {
    let id = IdentityId::generate();
    let mut transaction = pool.begin().await?;

    insert_identity(&mut transaction, id, IdentityKind::User, &new_user.username)
        .await
        .map_err(|error| match error {
            InsertIdentityError::UsernameTaken => CreateUserError::UsernameTaken,
            InsertIdentityError::Database(error) => CreateUserError::Database(error),
        })?;
    repository::insert_user(&mut transaction, id).await?;
    insert_profile(&mut transaction, id, &new_user.display_name).await?;
    repository::insert_primary_user_email(
        &mut transaction,
        UserEmailId::generate(),
        id,
        &new_user.email,
    )
    .await
    .map_err(|error| match error {
        InsertUserEmailError::EmailTaken => CreateUserError::EmailTaken,
        InsertUserEmailError::Database(error) => CreateUserError::Database(error),
    })?;

    transaction.commit().await?;
    Ok(id)
}
