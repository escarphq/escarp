// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::{PgConnection, PgPool};

use super::{EmailAddress, models::UserEmailId, repository};
use crate::{
    accounts::{
        DisplayName, IdentityId, IdentityKind, Username,
        identities::repository::{InsertIdentityError, insert_identity},
        profiles::repository::insert_profile,
    },
    instance::{PresentedInvitation, find_invitation_holder, lock_and_release_invitations},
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
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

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
        .await?;
    repository::insert_verification_email_request(connection, id).await?;

    Ok(id)
}

pub(crate) async fn reclaim_expired_registrations(
    connection: &mut PgConnection,
    username: &Username,
    presented: Option<&PresentedInvitation>,
) -> Result<u64, sqlx::Error> {
    let holder = match presented {
        Some(presented) => find_invitation_holder(connection, presented).await?,
        None => None,
    };
    let expired = repository::lock_expired_registrations(connection, username, holder).await?;
    if expired.is_empty() && presented.is_none() {
        return Ok(0);
    }
    lock_and_release_invitations(connection, &expired, presented).await?;
    repository::delete_identities(connection, &expired).await
}

pub(super) async fn delete_expired_registrations(
    pool: &PgPool,
    batch_size: i64,
) -> Result<u64, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    let expired = repository::lock_expired_registration_batch(&mut transaction, batch_size).await?;
    if expired.is_empty() {
        return Ok(0);
    }
    lock_and_release_invitations(&mut transaction, &expired, None).await?;
    let deleted = repository::delete_identities(&mut transaction, &expired).await?;
    transaction.commit().await?;
    Ok(deleted)
}
