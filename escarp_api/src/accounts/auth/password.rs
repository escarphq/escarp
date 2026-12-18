// SPDX-License-Identifier: AGPL-3.0-only

use std::{fmt, num::NonZeroUsize, sync::Arc, time::Duration};

use argon2::{
    Algorithm, Argon2, Params, PasswordHasher as _, PasswordVerifier as _, Version, password_hash,
};
use tokio::{sync::Semaphore, task::JoinError, time::timeout};

const MIN_PASSWORD_LENGTH: usize = 15;
const MAX_PASSWORD_LENGTH: usize = 128;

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

const UNKNOWN_ACCOUNT_PASSWORD_HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$s2m4MN4CEr0foIsattU2fQ$yoHcyZVDk1x9y58a3KHyySD2B53uIud9m3MKTc1r+QI";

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

pub(crate) struct PasswordCandidate(String);

impl PasswordCandidate {
    pub(crate) fn parse(input: String) -> Option<Self> {
        let length = input.chars().count();
        (1..=MAX_PASSWORD_LENGTH)
            .contains(&length)
            .then_some(Self(input))
    }
}

impl fmt::Debug for PasswordCandidate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("PasswordCandidate(<redacted>)")
    }
}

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
    #[error("password hashing is at capacity")]
    Busy,
}

#[derive(Clone)]
pub struct PasswordHasher {
    admissions: Arc<Semaphore>,
    workers: Arc<Semaphore>,
    max_wait: Duration,
}

impl PasswordHasher {
    pub fn new(concurrency: NonZeroUsize, queue_limit: usize, max_wait: Duration) -> Self {
        let workers = concurrency.get().min(Semaphore::MAX_PERMITS);
        let admissions = workers
            .saturating_add(queue_limit)
            .min(Semaphore::MAX_PERMITS);
        Self {
            admissions: Arc::new(Semaphore::new(admissions)),
            workers: Arc::new(Semaphore::new(workers)),
            max_wait,
        }
    }

    pub(crate) async fn hash_password(
        &self,
        password: Password,
    ) -> Result<PasswordHash, PasswordHashingError> {
        self.run_bounded(move || hash_with_argon2id(&password))
            .await?
    }

    pub(crate) async fn verify_password(
        &self,
        candidate: PasswordCandidate,
        stored_hash: Option<String>,
    ) -> Result<bool, PasswordHashingError> {
        self.run_bounded(move || verify_with_argon2(&candidate, stored_hash.as_deref()))
            .await?
    }

    async fn run_bounded<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, PasswordHashingError> {
        let admission = Arc::clone(&self.admissions)
            .try_acquire_owned()
            .map_err(|_| PasswordHashingError::Busy)?;
        let worker = timeout(self.max_wait, Arc::clone(&self.workers).acquire_owned())
            .await
            .map_err(|_| PasswordHashingError::Busy)?
            .map_err(|_| PasswordHashingError::Busy)?;

        tokio::task::spawn_blocking(move || {
            let _permits = (admission, worker);
            work()
        })
        .await
        .map_err(PasswordHashingError::Task)
    }
}

#[cfg(test)]
impl PasswordHasher {
    pub(super) fn occupy_all_capacity(&self) -> Vec<tokio::sync::OwnedSemaphorePermit> {
        [&self.admissions, &self.workers]
            .into_iter()
            .filter_map(|semaphore| {
                let available = u32::try_from(semaphore.available_permits()).ok()?;
                Arc::clone(semaphore).try_acquire_many_owned(available).ok()
            })
            .collect()
    }
}

fn hash_with_argon2id(password: &Password) -> Result<PasswordHash, PasswordHashingError> {
    Argon2::new(Algorithm::Argon2id, Version::V0x13, ARGON2_PARAMS)
        .hash_password(password.0.as_bytes())
        .map(|hash| PasswordHash(hash.to_string()))
        .map_err(PasswordHashingError::Argon2)
}

fn verify_with_argon2(
    candidate: &PasswordCandidate,
    stored_hash: Option<&str>,
) -> Result<bool, PasswordHashingError> {
    let hash = stored_hash.unwrap_or(UNKNOWN_ACCOUNT_PASSWORD_HASH);
    match Argon2::default().verify_password(candidate.0.as_bytes(), hash) {
        Ok(()) => Ok(stored_hash.is_some()),
        Err(password_hash::Error::PasswordInvalid) => Ok(false),
        Err(error) => Err(PasswordHashingError::Argon2(error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAX_WAIT: Duration = Duration::from_secs(5);

    fn hasher() -> PasswordHasher {
        PasswordHasher::new(NonZeroUsize::MIN, 4, MAX_WAIT)
    }

    fn password() -> Password {
        Password::parse("correct horse battery staple".to_owned()).unwrap()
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

    #[tokio::test]
    async fn rejects_requests_beyond_the_queue_limit() {
        let hasher = PasswordHasher::new(NonZeroUsize::MIN, 1, MAX_WAIT);

        let (first, second, third) = tokio::join!(
            hasher.hash_password(password()),
            hasher.hash_password(password()),
            hasher.hash_password(password()),
        );

        assert!(first.is_ok());
        assert!(second.is_ok());
        assert!(matches!(third, Err(PasswordHashingError::Busy)));
    }

    #[tokio::test]
    async fn stops_waiting_after_the_maximum_wait() {
        let hasher = PasswordHasher::new(NonZeroUsize::MIN, 1, Duration::from_millis(10));
        let _busy_worker = Arc::clone(&hasher.workers).acquire_owned().await.unwrap();

        let result = hasher.hash_password(password()).await;

        assert!(matches!(result, Err(PasswordHashingError::Busy)));
        assert_eq!(hasher.admissions.available_permits(), 2);
    }

    #[tokio::test]
    async fn releases_capacity_of_cancelled_requests() {
        let hasher = PasswordHasher::new(NonZeroUsize::MIN, 1, MAX_WAIT);
        let busy_worker = Arc::clone(&hasher.workers).acquire_owned().await.unwrap();
        let waiting = tokio::spawn({
            let hasher = hasher.clone();
            async move { hasher.hash_password(password()).await }
        });
        while hasher.admissions.available_permits() > 1 {
            tokio::task::yield_now().await;
        }

        waiting.abort();
        assert!(waiting.await.unwrap_err().is_cancelled());
        drop(busy_worker);

        assert_eq!(hasher.admissions.available_permits(), 2);
        assert!(hasher.hash_password(password()).await.is_ok());
    }

    #[tokio::test]
    async fn accepts_new_requests_once_capacity_is_free() {
        let hasher = PasswordHasher::new(NonZeroUsize::MIN, 0, MAX_WAIT);

        let (first, second) = tokio::join!(
            hasher.hash_password(password()),
            hasher.hash_password(password())
        );
        let third = hasher.hash_password(password()).await;

        assert!(first.is_ok());
        assert!(matches!(second, Err(PasswordHashingError::Busy)));
        assert!(third.is_ok());
    }

    fn candidate(input: &str) -> PasswordCandidate {
        PasswordCandidate::parse(input.to_owned()).unwrap()
    }

    #[test]
    fn accepts_any_candidate_within_the_maximum_length() {
        assert!(PasswordCandidate::parse("short".to_owned()).is_some());
        assert!(PasswordCandidate::parse("密".repeat(128)).is_some());
        assert!(PasswordCandidate::parse(String::new()).is_none());
        assert!(PasswordCandidate::parse("a".repeat(129)).is_none());
        assert_eq!(
            format!("{:?}", candidate("secret")),
            "PasswordCandidate(<redacted>)"
        );
    }

    #[tokio::test]
    async fn verifies_passwords_against_stored_hashes() {
        let hasher = hasher();
        let hash = hasher.hash_password(password()).await.unwrap();
        let stored = Some(hash.as_str().to_owned());

        let correct = hasher
            .verify_password(candidate("correct horse battery staple"), stored.clone())
            .await
            .unwrap();
        let wrong = hasher
            .verify_password(candidate("correct horse battery stapler"), stored)
            .await
            .unwrap();

        assert!(correct);
        assert!(!wrong);
    }

    #[tokio::test]
    async fn rejects_every_password_without_a_stored_hash() {
        let verified = hasher()
            .verify_password(candidate("correct horse battery staple"), None)
            .await
            .unwrap();

        assert!(!verified);
    }

    #[test]
    fn unknown_account_hash_uses_the_current_parameters() {
        let parsed = password_hash::phc::PasswordHash::new(UNKNOWN_ACCOUNT_PASSWORD_HASH).unwrap();

        let params = Params::try_from(&parsed).unwrap();

        assert_eq!(parsed.algorithm, Algorithm::Argon2id.ident());
        assert_eq!(params.m_cost(), ARGON2_MEMORY_KIB);
        assert_eq!(params.t_cost(), ARGON2_ITERATIONS);
        assert_eq!(params.p_cost(), ARGON2_PARALLELISM);
    }

    #[tokio::test]
    async fn verification_shares_the_hashing_capacity() {
        let hasher = PasswordHasher::new(NonZeroUsize::MIN, 0, MAX_WAIT);
        let _busy_worker = Arc::clone(&hasher.workers).acquire_owned().await.unwrap();
        let _admission = Arc::clone(&hasher.admissions)
            .acquire_owned()
            .await
            .unwrap();

        let result = hasher
            .verify_password(candidate("correct horse battery staple"), None)
            .await;

        assert!(matches!(result, Err(PasswordHashingError::Busy)));
    }
}
