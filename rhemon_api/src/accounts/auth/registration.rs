// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::PgPool;

use super::{
    password::{Password, PasswordError, PasswordHasher, PasswordHashingError},
    repository::insert_password_credential,
};
use crate::{
    accounts::{
        DisplayName, DisplayNameError, EmailAddress, EmailAddressError, IdentityId, Username,
        UsernameError,
        users::{CreateUserError, NewUser, create_user, reclaim_expired_registrations},
    },
    instance::{
        PresentedInvitation, RedemptionError, RegistrationRejection, read_settings,
        redeem_invitation, require_registration_access, share_settings,
    },
};

#[derive(Debug)]
pub struct Registration {
    username: Username,
    display_name: DisplayName,
    email: EmailAddress,
    password: Password,
    invitation: Option<PresentedInvitation>,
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
    pub fn parse(
        username: &str,
        display_name: Option<&str>,
        email: &str,
        password: String,
    ) -> Result<Self, RegistrationError> {
        let username = Username::parse_for_registration(username)?;
        let display_name = DisplayName::parse(display_name.unwrap_or(username.as_str()))?;
        let email = EmailAddress::parse(email)?;
        let password = Password::parse(password)?;

        Ok(Self {
            username,
            display_name,
            email,
            password,
            invitation: None,
        })
    }

    pub fn with_invitation_code(self, code: &str) -> Self {
        Self {
            invitation: Some(PresentedInvitation::from_input(code)),
            ..self
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RegisterUserError {
    #[error("username is already taken")]
    UsernameTaken,
    #[error(transparent)]
    PasswordHashing(#[from] PasswordHashingError),
    #[error(transparent)]
    Rejected(#[from] RegistrationRejection),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<RedemptionError> for RegisterUserError {
    fn from(error: RedemptionError) -> Self {
        match error {
            RedemptionError::Rejected(rejection) => Self::Rejected(rejection),
            RedemptionError::Database(error) => Self::Database(error),
        }
    }
}

pub async fn register_user(
    pool: &PgPool,
    password_hasher: &PasswordHasher,
    registration: Registration,
    reservation_period: Duration,
) -> Result<IdentityId, RegisterUserError> {
    let Registration {
        username,
        display_name,
        email,
        password,
        invitation: presented,
    } = registration;

    reject_early(pool, presented.as_ref(), &email).await?;
    let password_hash = password_hasher.hash_password(password).await?;
    let new_user = NewUser {
        username,
        display_name,
        email,
    };

    let mut transaction = pool.begin().await?;
    let settings = share_settings(&mut transaction).await?;
    let reclaimed =
        reclaim_expired_registrations(&mut transaction, &new_user.username, presented.as_ref())
            .await?;
    if reclaimed > 0 {
        tracing::info!(reclaimed, "reclaimed expired unverified registrations");
    }
    let invitation = require_registration_access(
        &mut transaction,
        settings.registration,
        presented.as_ref(),
        &new_user.email,
    )
    .await?;

    let id = create_user(&mut transaction, &new_user, reservation_period)
        .await
        .map_err(|error| match error {
            CreateUserError::UsernameTaken => RegisterUserError::UsernameTaken,
            CreateUserError::Database(error) => RegisterUserError::Database(error),
        })?;
    insert_password_credential(&mut transaction, id, &password_hash).await?;
    if let Some(invitation) = invitation {
        redeem_invitation(&mut transaction, &invitation, id).await?;
    }
    transaction.commit().await?;

    Ok(id)
}

async fn reject_early(
    pool: &PgPool,
    presented: Option<&PresentedInvitation>,
    email: &EmailAddress,
) -> Result<(), RegisterUserError> {
    let mut connection = pool.acquire().await?;
    let settings = read_settings(&mut *connection).await?;
    require_registration_access(&mut connection, settings.registration, presented, email).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use sha2::{Digest, Sha256};

    use super::*;

    const PASSWORD: &str = "correct horse battery staple";
    const INVITATION_CODE: &str = "RHMN-0123A-BCDEF-GHJKM-NPQRS";
    const RESERVATION_PERIOD: Duration = Duration::from_secs(3600);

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

    async fn invitation_redeemer(pool: &PgPool) -> Option<uuid::Uuid> {
        sqlx::query_scalar("SELECT redeemed_by FROM instance_invitations")
            .fetch_one(pool)
            .await
            .unwrap()
    }

    #[sqlx::test(migrations = "../migrations")]
    async fn busy_password_hashing_leaves_the_invitation_usable(pool: PgPool) {
        sqlx::query("UPDATE instance_settings SET registration = 'invitation_only'")
            .execute(&pool)
            .await
            .unwrap();
        let symbols = INVITATION_CODE.trim_start_matches("RHMN").replace('-', "");
        sqlx::query(
            "INSERT INTO instance_invitations (id, code_hash, kind)
             VALUES ($1, $2, 'transferable')",
        )
        .bind(uuid::Uuid::now_v7())
        .bind(Sha256::digest(symbols.as_bytes()).to_vec())
        .execute(&pool)
        .await
        .unwrap();
        let invited = || {
            parse("jane", None, "jane@example.com", PASSWORD)
                .unwrap()
                .with_invitation_code(INVITATION_CODE)
        };
        let hasher = PasswordHasher::new(NonZeroUsize::MIN, 0, Duration::ZERO);

        let occupied = hasher.occupy_all_capacity();
        let busy = register_user(&pool, &hasher, invited(), RESERVATION_PERIOD).await;
        assert!(matches!(
            busy,
            Err(RegisterUserError::PasswordHashing(
                PasswordHashingError::Busy
            ))
        ));
        assert_eq!(invitation_redeemer(&pool).await, None);

        drop(occupied);
        let registered = register_user(&pool, &hasher, invited(), RESERVATION_PERIOD)
            .await
            .unwrap();
        assert_eq!(invitation_redeemer(&pool).await, Some(registered.as_uuid()));
    }
}
