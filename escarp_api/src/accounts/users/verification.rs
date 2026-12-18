// SPDX-License-Identifier: AGPL-3.0-only

use std::{fmt, time::Duration};

use sha2::{Digest, Sha256};
use sqlx::PgPool;

use super::repository::{self, MarkEmailVerifiedError};
use crate::accounts::IdentityId;

const TOKEN_BYTES: usize = 32;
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
}

impl fmt::Debug for EmailVerificationToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("EmailVerificationToken(<redacted>)")
    }
}

fn hash_token(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

#[derive(Debug, thiserror::Error)]
pub enum IssueEmailVerificationError {
    #[error("the account has no pending email verification")]
    NotPending,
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
    validity: Duration,
) -> Result<EmailVerificationToken, IssueEmailVerificationError> {
    let token = EmailVerificationToken::generate().map_err(IssueEmailVerificationError::Random)?;
    let issued = repository::insert_email_verification_token(
        pool,
        &hash_token(token.as_str()),
        user_id,
        validity,
    )
    .await?;
    if !issued {
        return Err(IssueEmailVerificationError::NotPending);
    }
    Ok(token)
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
    fn redacts_debug_output() {
        let token = EmailVerificationToken::generate().unwrap();

        assert!(!format!("{token:?}").contains(token.as_str()));
    }
}
