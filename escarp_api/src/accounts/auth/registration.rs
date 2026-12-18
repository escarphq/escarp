// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::PgPool;

use super::{
    password::{Password, PasswordError, PasswordHasher, PasswordHashingError},
    repository::insert_password_credential,
};
use crate::accounts::{
    DisplayName, DisplayNameError, EmailAddress, EmailAddressError, IdentityId, Username,
    UsernameError,
    users::{CreateUserError, NewUser, create_user, reclaim_expired_registrations},
};

/// Validated registration input.
#[derive(Debug)]
pub struct Registration {
    username: Username,
    display_name: DisplayName,
    email: EmailAddress,
    password: Password,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RegistrationError {
    #[error(transparent)]
    Username(#[from] UsernameError),
    #[error(transparent)]
    DisplayName(#[from] DisplayNameError),
    #[error(transparent)]
    Email(#[from] EmailAddressError),
    #[error(transparent)]
    Password(#[from] PasswordError),
}

impl Registration {
    /// Without a display name, the username is used as display name.
    pub fn parse(
        username: &str,
        display_name: Option<&str>,
        email: &str,
        password: String,
    ) -> Result<Self, RegistrationError> {
        let username = Username::parse(username)?;
        let display_name = DisplayName::parse(display_name.unwrap_or(username.as_str()))?;
        let email = EmailAddress::parse(email)?;
        let password = Password::parse(password)?;

        Ok(Self {
            username,
            display_name,
            email,
            password,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistrationOutcome {
    Registered(IdentityId),
    /// Nothing was created. Callers must not reveal this to clients.
    EmailAlreadyRegistered,
}

#[derive(Debug, thiserror::Error)]
pub enum RegisterUserError {
    #[error("username is already taken")]
    UsernameTaken,
    #[error(transparent)]
    PasswordHashing(#[from] PasswordHashingError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

/// Registers an unverified user with a password credential. The account
/// reserves its username and email address for `reservation_period`.
pub async fn register_user(
    pool: &PgPool,
    password_hasher: &PasswordHasher,
    registration: Registration,
    reservation_period: Duration,
) -> Result<RegistrationOutcome, RegisterUserError> {
    let Registration {
        username,
        display_name,
        email,
        password,
    } = registration;

    // Hashing takes long, so it happens before any connection is acquired.
    let password_hash = password_hasher.hash_password(password).await?;
    let new_user = NewUser {
        username,
        display_name,
        email,
    };

    let mut transaction = pool.begin().await?;
    let reclaimed =
        reclaim_expired_registrations(&mut transaction, &new_user.username, &new_user.email)
            .await?;
    if reclaimed > 0 {
        tracing::info!(reclaimed, "reclaimed expired unverified registrations");
    }

    let id = match create_user(&mut transaction, &new_user, reservation_period).await {
        Ok(id) => id,
        Err(CreateUserError::UsernameTaken) => return Err(RegisterUserError::UsernameTaken),
        Err(CreateUserError::EmailTaken) => return Ok(RegistrationOutcome::EmailAlreadyRegistered),
        Err(CreateUserError::Database(error)) => return Err(error.into()),
    };
    insert_password_credential(&mut transaction, id, &password_hash).await?;
    transaction.commit().await?;

    Ok(RegistrationOutcome::Registered(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWORD: &str = "correct horse battery staple";

    fn parse(
        username: &str,
        display_name: Option<&str>,
        email: &str,
        password: &str,
    ) -> Result<Registration, RegistrationError> {
        Registration::parse(username, display_name, email, password.to_owned())
    }

    #[test]
    fn defaults_display_name_to_username() {
        let registration = parse("Jane_Doe", None, "jane@example.com", PASSWORD).unwrap();

        assert_eq!(registration.username.as_str(), "jane_doe");
        assert_eq!(registration.display_name.as_str(), "jane_doe");
    }

    #[test]
    fn keeps_explicit_display_name() {
        let registration = parse("jane", Some("Jane 🦊"), "jane@example.com", PASSWORD).unwrap();

        assert_eq!(registration.display_name.as_str(), "Jane 🦊");
    }

    #[test]
    fn reports_the_invalid_field() {
        assert_eq!(
            parse("a", None, "jane@example.com", PASSWORD).unwrap_err(),
            RegistrationError::Username(UsernameError::InvalidLength)
        );
        assert_eq!(
            parse("admin", None, "jane@example.com", PASSWORD).unwrap_err(),
            RegistrationError::Username(UsernameError::Reserved)
        );
        assert_eq!(
            parse("jane", Some("   "), "jane@example.com", PASSWORD).unwrap_err(),
            RegistrationError::DisplayName(DisplayNameError::Blank)
        );
        assert_eq!(
            parse("jane", None, "jane@localhost", PASSWORD).unwrap_err(),
            RegistrationError::Email(EmailAddressError::Invalid)
        );
        assert_eq!(
            parse("jane", None, "jane@example.com", "too short").unwrap_err(),
            RegistrationError::Password(PasswordError::TooShort)
        );
    }

    #[test]
    fn redacts_private_fields_in_debug_output() {
        let registration = parse("jane", None, "jane@example.com", PASSWORD).unwrap();

        let debug = format!("{registration:?}");

        assert!(!debug.contains(PASSWORD));
        assert!(!debug.contains("jane@example.com"));
    }
}
