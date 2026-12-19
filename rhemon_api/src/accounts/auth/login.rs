// SPDX-License-Identifier: AGPL-3.0-only

use sha2::{Digest, Sha256};
use sqlx::PgPool;

use super::{
    password::{PasswordCandidate, PasswordHasher, PasswordHashingError},
    repository::find_login_credential,
};
use crate::accounts::{EmailAddress, IdentityId, Username};

#[derive(Debug)]
pub(crate) enum LoginIdentifier {
    Username(Username),
    Email(EmailAddress),
}

impl LoginIdentifier {
    pub(crate) fn parse(input: &str) -> Option<Self> {
        if input.contains('@') {
            EmailAddress::parse(input).ok().map(Self::Email)
        } else {
            Username::parse(input).ok().map(Self::Username)
        }
    }
}

pub(crate) fn login_attempt_key(identifier: &str) -> [u8; 32] {
    let canonical = match LoginIdentifier::parse(identifier) {
        Some(LoginIdentifier::Username(username)) => format!("username:{}", username.as_str()),
        Some(LoginIdentifier::Email(email)) => format!("email:{}", email.normalized()),
        None => format!("invalid:{}", identifier.trim().to_lowercase()),
    };
    Sha256::digest(canonical.as_bytes()).into()
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum LogInError {
    #[error("the username, email address or password is incorrect")]
    InvalidCredentials,
    #[error("the email address of this account is not verified")]
    EmailNotVerified,
    #[error(transparent)]
    PasswordHashing(#[from] PasswordHashingError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub(crate) struct VerifiedLogin {
    pub(crate) user_id: IdentityId,
    pub(crate) password_hash: String,
}

pub(crate) async fn verify_login(
    pool: &PgPool,
    password_hasher: &PasswordHasher,
    identifier: &str,
    password: String,
) -> Result<VerifiedLogin, LogInError> {
    let Some(password) = PasswordCandidate::parse(password) else {
        return Err(LogInError::InvalidCredentials);
    };
    let credential = match LoginIdentifier::parse(identifier) {
        Some(identifier) => find_login_credential(pool, &identifier).await?,
        None => None,
    };

    let stored_hash = credential
        .as_ref()
        .map(|credential| credential.password_hash.clone());
    let password_matches = password_hasher
        .verify_password(password, stored_hash)
        .await?;
    let Some(credential) = credential.filter(|_| password_matches) else {
        return Err(LogInError::InvalidCredentials);
    };
    if !credential.verified {
        return Err(LogInError::EmailNotVerified);
    }
    Ok(VerifiedLogin {
        user_id: credential.user_id,
        password_hash: credential.password_hash,
    })
}

#[cfg(test)]
mod tests {
    use std::{num::NonZeroUsize, time::Duration};

    use super::*;

    #[test]
    fn distinguishes_usernames_from_email_addresses() {
        assert!(matches!(
            LoginIdentifier::parse("Jane_Doe"),
            Some(LoginIdentifier::Username(username)) if username.as_str() == "jane_doe"
        ));
        assert!(matches!(
            LoginIdentifier::parse(" Jane@Example.com "),
            Some(LoginIdentifier::Email(email)) if email.normalized() == "jane@example.com"
        ));
        assert!(LoginIdentifier::parse("a").is_none());
        assert!(LoginIdentifier::parse("jane@localhost").is_none());
    }

    #[test]
    fn derives_attempt_keys_from_the_canonical_identifier() {
        assert_eq!(login_attempt_key("Jane"), login_attempt_key("jane"));
        assert_eq!(
            login_attempt_key("Jane@Example.com"),
            login_attempt_key("jane@example.com")
        );
        assert_ne!(login_attempt_key("jane"), login_attempt_key("john"));
        assert_eq!(login_attempt_key(" x "), login_attempt_key("X"));
    }

    #[sqlx::test(migrations = "../migrations")]
    async fn verifies_a_password_for_unknown_and_malformed_identifiers(pool: PgPool) {
        let hasher = PasswordHasher::new(NonZeroUsize::MIN, 0, Duration::ZERO);
        let _occupied = hasher.occupy_all_capacity();

        for identifier in ["nobody", "nobody@example.com", "!"] {
            let result = verify_login(
                &pool,
                &hasher,
                identifier,
                "correct horse battery staple".to_owned(),
            )
            .await;

            assert!(
                matches!(
                    result,
                    Err(LogInError::PasswordHashing(PasswordHashingError::Busy))
                ),
                "{identifier} skipped password verification"
            );
        }
    }
}
