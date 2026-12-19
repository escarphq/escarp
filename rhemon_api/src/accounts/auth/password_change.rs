// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::PgPool;

use super::{
    password::{Password, PasswordCandidate, PasswordError, PasswordHasher, PasswordHashingError},
    password_reset::invalidate_password_resets,
    repository::{find_password_hash, lock_user, replace_password_hash},
};
use crate::accounts::sessions::{AuthenticatedSession, revoke_other_sessions};

pub(crate) struct PasswordChange {
    pub(crate) current_password: String,
    pub(crate) new_password: String,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum ChangePasswordError {
    #[error("the current password is incorrect")]
    IncorrectPassword,
    #[error("the new password must differ from the current password")]
    Unchanged,
    #[error(transparent)]
    InvalidPassword(PasswordError),
    #[error("the password was changed by another request, try again")]
    ConcurrentChange,
    #[error(transparent)]
    PasswordHashing(#[from] PasswordHashingError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub(crate) async fn change_password(
    pool: &PgPool,
    password_hasher: &PasswordHasher,
    session: &AuthenticatedSession,
    change: PasswordChange,
) -> Result<u64, ChangePasswordError> {
    if change.new_password == change.current_password {
        return Err(ChangePasswordError::Unchanged);
    }
    let new_password =
        Password::parse(change.new_password).map_err(ChangePasswordError::InvalidPassword)?;
    let current_password = PasswordCandidate::parse(change.current_password)
        .ok_or(ChangePasswordError::IncorrectPassword)?;

    let current_hash = find_password_hash(pool, session.user_id).await?;
    let verified = password_hasher
        .verify_password(current_password, current_hash.clone())
        .await?;
    let Some(current_hash) = current_hash.filter(|_| verified) else {
        return Err(ChangePasswordError::IncorrectPassword);
    };
    let new_hash = password_hasher.hash_password(new_password).await?;

    let mut transaction = pool.begin().await?;
    lock_user(&mut transaction, session.user_id).await?;
    if !replace_password_hash(&mut transaction, session.user_id, &current_hash, &new_hash).await? {
        return Err(ChangePasswordError::ConcurrentChange);
    }
    invalidate_password_resets(&mut transaction, session.user_id).await?;
    let revoked = revoke_other_sessions(&mut *transaction, session.user_id, session.id).await?;
    transaction.commit().await?;
    Ok(revoked)
}
