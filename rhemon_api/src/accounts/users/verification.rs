// SPDX-License-Identifier: AGPL-3.0-only

use std::{fmt, time::Duration};

use hmac::{Hmac, KeyInit, Mac};
use serde_json::json;
use sha2::Sha256;
use sqlx::PgPool;

use super::repository::{self, MarkEmailVerifiedError};
use crate::{
    accounts::{
        IdentityId, Username,
        secret_token::{generate_secret_token, hash_secret_token, is_well_formed_secret_token},
    },
    audit::{AuditEvent, record_audit_event},
};

const MIN_RECIPIENT_HASH_KEY_BYTES: usize = 32;

pub struct EmailVerificationToken(String);

impl EmailVerificationToken {
    fn generate() -> Result<Self, getrandom::Error> {
        generate_secret_token().map(Self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn parse(input: &str) -> Option<Self> {
        is_well_formed_secret_token(input).then(|| Self(input.to_owned()))
    }
}

impl fmt::Debug for EmailVerificationToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("EmailVerificationToken(<redacted>)")
    }
}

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

    pub(crate) fn hash_recipient(&self, normalized_address: &str) -> [u8; 32] {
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
        &hash_secret_token(token.as_str()),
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

pub async fn confirm_email_verification(
    pool: &PgPool,
    token: &str,
) -> Result<IdentityId, ConfirmEmailVerificationError> {
    let token_hash = hash_secret_token(token);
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperatorVerification {
    Verified,
    AlreadyVerified,
}

#[derive(Debug, thiserror::Error)]
pub enum VerifyAccountError {
    #[error("no user account has this username")]
    UnknownAccount,
    #[error("the registration has expired; the person has to register again")]
    RegistrationExpired,
    #[error("the account has no unverified email address")]
    NoEmailAddress,
    #[error("another account has already verified this email address")]
    EmailAddressTaken,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub async fn verify_account_by_operator(
    pool: &PgPool,
    username: &str,
) -> Result<OperatorVerification, VerifyAccountError> {
    let username = Username::parse(username).map_err(|_| VerifyAccountError::UnknownAccount)?;
    let mut transaction = pool.begin().await?;
    let registration = repository::lock_registration_by_username(&mut transaction, &username)
        .await?
        .ok_or(VerifyAccountError::UnknownAccount)?;
    if registration.verified {
        return Ok(OperatorVerification::AlreadyVerified);
    }
    if !registration.current {
        return Err(VerifyAccountError::RegistrationExpired);
    }
    let user_id = registration.user_id;
    let email_id = repository::find_unverified_primary_email(&mut transaction, user_id)
        .await?
        .ok_or(VerifyAccountError::NoEmailAddress)?;
    let verified = repository::mark_email_verified(&mut transaction, email_id, user_id)
        .await
        .map_err(|error| match error {
            MarkEmailVerifiedError::AddressTaken => VerifyAccountError::EmailAddressTaken,
            MarkEmailVerifiedError::Database(error) => VerifyAccountError::Database(error),
        })?;
    if !verified {
        return Err(VerifyAccountError::NoEmailAddress);
    }
    repository::finish_user_verification(&mut transaction, user_id, email_id).await?;
    record_audit_event(
        &mut transaction,
        AuditEvent {
            actor: None,
            action: "account.verified",
            target_type: "identity",
            target_id: user_id.as_uuid(),
            details: json!({ "source": "command_line" }),
        },
    )
    .await?;
    transaction.commit().await?;
    Ok(OperatorVerification::Verified)
}

#[cfg(test)]
mod tests {
    use sha2::Digest;

    use super::*;

    #[test]
    fn redacts_debug_output() {
        let token = EmailVerificationToken::generate().unwrap();
        let key = RecipientHashKey::from_hex(&"ab".repeat(32)).unwrap();

        assert!(!format!("{token:?}").contains(token.as_str()));
        assert!(!format!("{key:?}").to_lowercase().contains("abab"));
    }

    #[test]
    fn matches_the_rfc_4231_hmac_sha256_test_vector() {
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
