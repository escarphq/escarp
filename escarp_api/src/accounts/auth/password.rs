// SPDX-License-Identifier: AGPL-3.0-only

use std::{fmt, num::NonZeroUsize, sync::Arc};

use argon2::{Algorithm, Argon2, Params, PasswordHasher as _, Version, password_hash};
use tokio::{sync::Semaphore, task::JoinError};

const MIN_PASSWORD_LENGTH: usize = 15;
const MAX_PASSWORD_LENGTH: usize = 128;

// OWASP Password Storage Cheat Sheet: Argon2id with 19 MiB, 2 iterations
// and 1 degree of parallelism.
const ARGON2_MEMORY_KIB: u32 = 19 * 1024;
const ARGON2_ITERATIONS: u32 = 2;
const ARGON2_PARALLELISM: u32 = 1;
const ARGON2_PARAMS: Params = match Params::new(
    ARGON2_MEMORY_KIB,
    ARGON2_ITERATIONS,
    ARGON2_PARALLELISM,
    None,
) {
    Ok(params) => params,
    Err(_) => panic!("invalid Argon2 parameters"),
};

/// A password exactly as entered: never trimmed, normalized or truncated.
/// Its length is counted in Unicode scalar values.
pub struct Password(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PasswordError {
    #[error("password must be at least 15 characters long")]
    TooShort,
    #[error("password must not be longer than 128 characters")]
    TooLong,
}

impl Password {
    pub fn parse(password: String) -> Result<Self, PasswordError> {
        let length = password.chars().count();
        if length < MIN_PASSWORD_LENGTH {
            return Err(PasswordError::TooShort);
        }
        if length > MAX_PASSWORD_LENGTH {
            return Err(PasswordError::TooLong);
        }
        Ok(Self(password))
    }
}

impl fmt::Debug for Password {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Password(<redacted>)")
    }
}

/// An Argon2id password hash in PHC string format.
pub(crate) struct PasswordHash(String);

impl PasswordHash {
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for PasswordHash {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("PasswordHash(<redacted>)")
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PasswordHashingError {
    #[error("password hashing failed")]
    Argon2(#[source] password_hash::Error),
    #[error("password hashing task failed")]
    Task(#[source] JoinError),
    #[error("password hashing is unavailable")]
    Unavailable,
}

/// Hashes passwords on the blocking thread pool. Hashing is memory- and
/// CPU-intensive, so the number of concurrent hashes is bounded.
#[derive(Clone)]
pub struct PasswordHasher {
    permits: Arc<Semaphore>,
}

impl PasswordHasher {
    pub fn new(max_concurrent_hashes: NonZeroUsize) -> Self {
        let permits = max_concurrent_hashes.get().min(Semaphore::MAX_PERMITS);
        Self {
            permits: Arc::new(Semaphore::new(permits)),
        }
    }

    pub(crate) async fn hash_password(
        &self,
        password: Password,
    ) -> Result<PasswordHash, PasswordHashingError> {
        let permit = Arc::clone(&self.permits)
            .acquire_owned()
            .await
            .map_err(|_| PasswordHashingError::Unavailable)?;

        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            hash_with_argon2id(&password)
        })
        .await
        .map_err(PasswordHashingError::Task)?
    }
}

fn hash_with_argon2id(password: &Password) -> Result<PasswordHash, PasswordHashingError> {
    Argon2::new(Algorithm::Argon2id, Version::V0x13, ARGON2_PARAMS)
        .hash_password(password.0.as_bytes())
        .map(|hash| PasswordHash(hash.to_string()))
        .map_err(PasswordHashingError::Argon2)
}

#[cfg(test)]
mod tests {
    use argon2::PasswordVerifier;

    use super::*;

    fn hasher() -> PasswordHasher {
        PasswordHasher::new(NonZeroUsize::MIN)
    }

    fn verify(password: &str, hash: &PasswordHash) -> bool {
        Argon2::default()
            .verify_password(password.as_bytes(), hash.as_str())
            .is_ok()
    }

    fn salt_of(hash: &PasswordHash) -> &str {
        hash.as_str().split('$').nth(4).unwrap()
    }

    #[test]
    fn enforces_length_limits() {
        assert_eq!(
            Password::parse("a".repeat(14)).unwrap_err(),
            PasswordError::TooShort
        );
        assert!(Password::parse("a".repeat(15)).is_ok());
        assert!(Password::parse("a".repeat(128)).is_ok());
        assert_eq!(
            Password::parse("a".repeat(129)).unwrap_err(),
            PasswordError::TooLong
        );
    }

    #[test]
    fn counts_unicode_characters_instead_of_bytes() {
        assert!(Password::parse("🦊".repeat(15)).is_ok());
        assert_eq!(
            Password::parse("ä".repeat(14)).unwrap_err(),
            PasswordError::TooShort
        );
        assert!(Password::parse("密".repeat(128)).is_ok());
        assert_eq!(
            Password::parse("密".repeat(129)).unwrap_err(),
            PasswordError::TooLong
        );
    }

    #[test]
    fn keeps_spaces_and_special_characters_unchanged() {
        let input = "  correct horse \t battery staple!§$%  ";

        let password = Password::parse(input.to_owned()).unwrap();

        assert_eq!(password.0, input);
    }

    #[test]
    fn requires_no_character_composition() {
        assert!(Password::parse("aaaaaaaaaaaaaaa".to_owned()).is_ok());
    }

    #[test]
    fn redacts_debug_output() {
        let password = Password::parse("correct horse battery staple".to_owned()).unwrap();

        assert_eq!(format!("{password:?}"), "Password(<redacted>)");
    }

    #[tokio::test]
    async fn hashes_with_argon2id_in_phc_format() {
        let password = "correct horse battery staple";

        let hash = hasher()
            .hash_password(Password::parse(password.to_owned()).unwrap())
            .await
            .unwrap();

        assert!(hash.as_str().starts_with("$argon2id$v=19$m=19456,t=2,p=1$"));
        assert!(!hash.as_str().contains(password));
        assert!(verify(password, &hash));
        assert!(!verify("correct horse battery stapler", &hash));
    }

    #[tokio::test]
    async fn verifies_unicode_passwords_without_normalization() {
        let composed = "Pa\u{00e9}sswort mit Umlauten äöü 🦊";
        let decomposed = "Pae\u{0301}sswort mit Umlauten äöü 🦊";

        let hash = hasher()
            .hash_password(Password::parse(composed.to_owned()).unwrap())
            .await
            .unwrap();

        assert!(verify(composed, &hash));
        assert!(!verify(decomposed, &hash));
    }

    #[tokio::test]
    async fn uses_a_unique_salt_for_every_hash() {
        let password = "correct horse battery staple";
        let hasher = hasher();

        let (first, second) = tokio::join!(
            hasher.hash_password(Password::parse(password.to_owned()).unwrap()),
            hasher.hash_password(Password::parse(password.to_owned()).unwrap()),
        );
        let (first, second) = (first.unwrap(), second.unwrap());

        assert_ne!(first.as_str(), second.as_str());
        assert_ne!(salt_of(&first), salt_of(&second));
        assert!(verify(password, &first));
        assert!(verify(password, &second));
    }

    #[test]
    fn redacts_hash_debug_output() {
        let hash = PasswordHash("$argon2id$v=19$secret".to_owned());

        assert_eq!(format!("{hash:?}"), "PasswordHash(<redacted>)");
    }
}
