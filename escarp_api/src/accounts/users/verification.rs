// SPDX-License-Identifier: AGPL-3.0-only

use std::{fmt, time::Duration};

use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use super::EmailAddress;
use super::repository::{self, MarkEmailVerifiedError};
use crate::accounts::{IdentityId, Username};

const TOKEN_BYTES: usize = 32;
const MIN_RECIPIENT_HASH_KEY_BYTES: usize = 32;
const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

// Only the SHA-256 hash of a token is stored. Tokens are single-use and bound
// to one email row of one account.
pub struct EmailVerificationToken(String);

impl EmailVerificationToken {
    fn generate() -> Result<Self, getrandom::Error> {
        let mut bytes = [0_u8; TOKEN_BYTES];
        getrandom::fill(&mut bytes)?;
        let mut token = String::with_capacity(TOKEN_BYTES * 2);
        for byte in bytes {
            token.push(char::from(HEX_DIGITS[usize::from(byte >> 4)]));
            token.push(char::from(HEX_DIGITS[usize::from(byte & 0x0f)]));
        }
        Ok(Self(token))
    }

    // Never log the secret or return it through the API.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn parse(input: &str) -> Option<Self> {
        let valid =
            input.len() == TOKEN_BYTES * 2 && input.bytes().all(|byte| HEX_DIGITS.contains(&byte));
        valid.then(|| Self(input.to_owned()))
    }
}

impl fmt::Debug for EmailVerificationToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("EmailVerificationToken(<redacted>)")
    }
}

fn hash_token(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

// Delivery records identify recipients by a keyed hash, so a database dump
// alone does not reveal which addresses received verification emails, and
// known addresses cannot be confirmed by hashing them. All instances must use
// the same key; a new key starts the per-recipient limits afresh.
#[derive(Clone)]
pub struct RecipientHashKey {
    bytes: Vec<u8>,
    mac: Hmac<Sha256>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RecipientHashKeyError {
    #[error("must be hexadecimal")]
    NotHexadecimal,
    #[error("must be at least {MIN_RECIPIENT_HASH_KEY_BYTES} bytes")]
    TooShort,
}

impl RecipientHashKey {
    pub fn from_hex(input: &str) -> Result<Self, RecipientHashKeyError> {
        let digits = input.as_bytes();
        if !digits.len().is_multiple_of(2) {
            return Err(RecipientHashKeyError::NotHexadecimal);
        }
        let bytes = digits
            .chunks_exact(2)
            .map(|pair| match pair {
                [high, low] => Some(hex_value(*high)? << 4 | hex_value(*low)?),
                _ => None,
            })
            .collect::<Option<Vec<u8>>>()
            .ok_or(RecipientHashKeyError::NotHexadecimal)?;
        if bytes.len() < MIN_RECIPIENT_HASH_KEY_BYTES {
            return Err(RecipientHashKeyError::TooShort);
        }
        let mac = Hmac::new_from_slice(&bytes).map_err(|_| RecipientHashKeyError::TooShort)?;
        Ok(Self { bytes, mac })
    }

    fn hash_recipient(&self, normalized_address: &str) -> [u8; 32] {
        let mut mac = self.mac.clone();
        mac.update(normalized_address.as_bytes());
        mac.finalize().into_bytes().into()
    }
}

fn hex_value(digit: u8) -> Option<u8> {
    char::from(digit)
        .to_digit(16)
        .and_then(|value| u8::try_from(value).ok())
}

impl PartialEq for RecipientHashKey {
    fn eq(&self, other: &Self) -> bool {
        self.bytes == other.bytes
    }
}

impl Eq for RecipientHashKey {}

impl fmt::Debug for RecipientHashKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("RecipientHashKey(<redacted>)")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmailVerificationLimits {
    pub per_recipient: u32,
    pub per_account: u32,
    pub window: Duration,
}

pub struct IssuedEmailVerification {
    pub token: EmailVerificationToken,
    pub recipient: String,
    pub username: String,
    pub expires_at_utc: String,
}

#[derive(Debug, thiserror::Error)]
pub enum IssueEmailVerificationError {
    #[error("the account has no pending email verification")]
    NotPending,
    #[error("too many verification emails were requested recently")]
    LimitReached,
    #[error("failed to generate a verification token")]
    Random(#[source] getrandom::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum ConfirmEmailVerificationError {
    #[error("the verification token is invalid or expired")]
    InvalidToken,
    #[error("the email address is already verified by another account")]
    EmailAddressTaken,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

// Every issued token counts against the limits before it is delivered, so
// failed deliveries and retries cannot exceed them.
pub async fn issue_email_verification(
    pool: &PgPool,
    user_id: IdentityId,
    limits: &EmailVerificationLimits,
    recipient_hash_key: &RecipientHashKey,
    validity: Duration,
) -> Result<IssuedEmailVerification, IssueEmailVerificationError> {
    let mut transaction = pool.begin().await?;
    let Some(target) =
        repository::lock_pending_verification_target(&mut transaction, user_id).await?
    else {
        return Err(IssueEmailVerificationError::NotPending);
    };

    let recipient_hash = recipient_hash_key.hash_recipient(&target.normalized_address);
    repository::lock_recipient(&mut transaction, &recipient_hash).await?;
    let recent = repository::count_recent_deliveries(
        &mut transaction,
        &recipient_hash,
        user_id,
        limits.window,
    )
    .await?;
    if recent.to_recipient >= i64::from(limits.per_recipient)
        || recent.to_account >= i64::from(limits.per_account)
    {
        return Err(IssueEmailVerificationError::LimitReached);
    }

    let token = EmailVerificationToken::generate().map_err(IssueEmailVerificationError::Random)?;
    repository::record_delivery(&mut transaction, &recipient_hash, user_id).await?;
    let expires_at_utc = repository::insert_email_verification_token(
        &mut transaction,
        &hash_token(token.as_str()),
        target.email_id,
        user_id,
        validity,
    )
    .await?;
    transaction.commit().await?;

    Ok(IssuedEmailVerification {
        token,
        recipient: target.address,
        username: target.username,
        expires_at_utc,
    })
}

pub async fn find_pending_registration(
    pool: &PgPool,
    username: &Username,
    email: &EmailAddress,
) -> Result<Option<IdentityId>, sqlx::Error> {
    repository::find_pending_registration(pool, username, email).await
}

// The account row is locked before the token is consumed, in the same order
// as reclamation, so the two are serialized. Reclamation deletes the tokens,
// so they can never confirm a later account with the same username or address.
pub async fn confirm_email_verification(
    pool: &PgPool,
    token: &str,
) -> Result<IdentityId, ConfirmEmailVerificationError> {
    let token_hash = hash_token(token);
    let Some((user_id, email_id)) =
        repository::find_email_verification_target(pool, &token_hash).await?
    else {
        return Err(ConfirmEmailVerificationError::InvalidToken);
    };

    let mut transaction = pool.begin().await?;
    if !repository::lock_unexpired_user(&mut transaction, user_id).await?
        || !repository::consume_email_verification_token(&mut transaction, &token_hash, email_id)
            .await?
    {
        return Err(ConfirmEmailVerificationError::InvalidToken);
    }

    let verified = repository::mark_email_verified(&mut transaction, email_id, user_id)
        .await
        .map_err(|error| match error {
            MarkEmailVerifiedError::AddressTaken => {
                ConfirmEmailVerificationError::EmailAddressTaken
            }
            MarkEmailVerifiedError::Database(error) => {
                ConfirmEmailVerificationError::Database(error)
            }
        })?;
    if !verified {
        return Err(ConfirmEmailVerificationError::InvalidToken);
    }

    repository::finish_user_verification(&mut transaction, user_id, email_id).await?;
    transaction.commit().await?;
    Ok(user_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_unique_hex_tokens() {
        let first = EmailVerificationToken::generate().unwrap();
        let second = EmailVerificationToken::generate().unwrap();

        assert_eq!(first.as_str().len(), TOKEN_BYTES * 2);
        assert!(first.as_str().chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(first.as_str(), second.as_str());
    }

    #[test]
    fn stores_only_a_hash_of_the_token() {
        let token = EmailVerificationToken::generate().unwrap();

        let hash = hash_token(token.as_str());

        assert_ne!(hash.as_slice(), token.as_str().as_bytes());
        assert_eq!(hash, hash_token(token.as_str()));
    }

    #[test]
    fn parses_only_well_formed_tokens() {
        let token = EmailVerificationToken::generate().unwrap();

        assert!(EmailVerificationToken::parse(token.as_str()).is_some());
        for invalid in [
            "",
            "abc",
            &token.as_str().to_uppercase(),
            &format!("{}0", token.as_str()),
            &"g".repeat(TOKEN_BYTES * 2),
        ] {
            assert!(
                EmailVerificationToken::parse(invalid).is_none(),
                "{invalid}"
            );
        }
    }

    #[test]
    fn redacts_debug_output() {
        let token = EmailVerificationToken::generate().unwrap();
        let key = RecipientHashKey::from_hex(&"ab".repeat(32)).unwrap();

        assert!(!format!("{token:?}").contains(token.as_str()));
        assert!(!format!("{key:?}").to_lowercase().contains("abab"));
    }

    #[test]
    fn hashes_recipients_with_hmac_sha256() {
        // RFC 4231, test case 6 key (131 bytes of 0xaa).
        let key = RecipientHashKey::from_hex(&"aa".repeat(131)).unwrap();

        let hash = key.hash_recipient("Test Using Larger Than Block-Size Key - Hash Key First");

        assert_eq!(
            hash.iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>(),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    #[test]
    fn recipient_hashes_depend_on_the_key() {
        let first = RecipientHashKey::from_hex(&"01".repeat(32)).unwrap();
        let second = RecipientHashKey::from_hex(&"02".repeat(32)).unwrap();

        assert_eq!(
            first.hash_recipient("jane@example.com"),
            first.hash_recipient("jane@example.com")
        );
        assert_ne!(
            first.hash_recipient("jane@example.com"),
            second.hash_recipient("jane@example.com")
        );
        assert_ne!(
            first.hash_recipient("jane@example.com").as_slice(),
            Sha256::digest(b"jane@example.com").as_slice()
        );
    }

    #[test]
    fn rejects_weak_or_malformed_recipient_hash_keys() {
        for short in ["", &"ab".repeat(31)] {
            assert_eq!(
                RecipientHashKey::from_hex(short),
                Err(RecipientHashKeyError::TooShort)
            );
        }
        for malformed in [&"a".repeat(65), &"zz".repeat(32), &"é".repeat(64)] {
            assert_eq!(
                RecipientHashKey::from_hex(malformed),
                Err(RecipientHashKeyError::NotHexadecimal)
            );
        }
        assert!(RecipientHashKey::from_hex(&"AB".repeat(32)).is_ok());
    }
}
