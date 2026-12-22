// SPDX-License-Identifier: AGPL-3.0-only

use std::{fmt, time::Duration};

use serde_json::json;
use sqlx::PgPool;

use super::repository::{self, ClaimedPasswordResetEmail};
use crate::{
    accounts::{
        EmailAddress, IdentityId, RecipientHashKey, Username,
        auth::{
            password::{Password, PasswordHasher, PasswordHashingError},
            repository::{lock_user, set_password_hash},
        },
        bots::{OwnerCredentialChange, revoke_owner_bot_tokens},
        secret_token::{generate_secret_token, hash_secret_token, is_well_formed_secret_token},
        sessions::revoke_all_sessions,
        users::lock_recipient,
    },
    audit::{AuditEvent, record_audit_event},
};

const TOKEN_VALIDITY: Duration = Duration::from_secs(30 * 60);
pub(super) const REQUEST_VALIDITY: Duration = Duration::from_secs(30 * 60);

pub(super) struct PasswordResetToken(String);

impl PasswordResetToken {
    fn generate() -> Result<Self, getrandom::Error> {
        generate_secret_token().map(Self)
    }

    pub(super) fn parse(input: &str) -> Option<Self> {
        is_well_formed_secret_token(input).then(|| Self(input.to_owned()))
    }

    fn hash(&self) -> [u8; 32] {
        hash_secret_token(&self.0)
    }

    pub(super) fn link(&self, public_app_url: &str) -> String {
        format!("{public_app_url}/reset-password#token={}", self.0)
    }
}

impl fmt::Debug for PasswordResetToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("PasswordResetToken(<redacted>)")
    }
}

#[derive(Debug, Clone)]
pub struct PasswordResetEmailSettings {
    pub public_app_url: String,
    pub recipient_limit: u32,
    pub limit_window: Duration,
    pub recipient_hash_key: RecipientHashKey,
}

pub(super) struct IssuedPasswordReset {
    pub(super) token: PasswordResetToken,
    pub(super) recipient: String,
    pub(super) username: String,
    pub(super) expires_at_utc: String,
}

#[derive(Debug, thiserror::Error)]
pub(super) enum IssuePasswordResetError {
    #[error("the password reset request is no longer pending")]
    NotPending,
    #[error("too many password reset emails were requested recently")]
    LimitReached,
    #[error("failed to generate a password reset token")]
    Random(#[source] getrandom::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, thiserror::Error)]
pub(super) enum ResetPasswordError {
    #[error("the password reset token is invalid or expired")]
    InvalidToken,
    #[error(transparent)]
    PasswordHashing(#[from] PasswordHashingError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub struct OperatorPasswordReset {
    link: String,
    pub expires_at_utc: String,
}

impl OperatorPasswordReset {
    pub fn link(&self) -> &str {
        &self.link
    }
}

impl fmt::Debug for OperatorPasswordReset {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OperatorPasswordReset")
            .field("link", &"<redacted>")
            .field("expires_at_utc", &self.expires_at_utc)
            .finish()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum OperatorPasswordResetError {
    #[error("no user account has this username")]
    UnknownAccount,
    #[error("the account is not verified")]
    AccountNotVerified,
    #[error("the account has no verified email address")]
    NoVerifiedEmailAddress,
    #[error("the account has no password and signs in another way")]
    NoPassword,
    #[error("failed to generate a password reset token")]
    Random(#[source] getrandom::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub async fn issue_password_reset_by_operator(
    pool: &PgPool,
    username: &str,
    public_app_url: &str,
) -> Result<OperatorPasswordReset, OperatorPasswordResetError> {
    let username =
        Username::parse(username).map_err(|_| OperatorPasswordResetError::UnknownAccount)?;
    let mut transaction = pool.begin().await?;
    let Some((user_id, email_id)) =
        repository::lock_verified_email_by_username(&mut transaction, &username).await?
    else {
        return Err(
            match repository::find_user_state(&mut transaction, &username).await? {
                None => OperatorPasswordResetError::UnknownAccount,
                Some((_, false)) => OperatorPasswordResetError::NoPassword,
                Some((false, true)) => OperatorPasswordResetError::AccountNotVerified,
                Some((true, true)) => OperatorPasswordResetError::NoVerifiedEmailAddress,
            },
        );
    };
    let token = PasswordResetToken::generate().map_err(OperatorPasswordResetError::Random)?;
    repository::invalidate_password_resets(&mut transaction, user_id).await?;
    let expires_at_utc = repository::insert_password_reset_token(
        &mut transaction,
        &token.hash(),
        email_id,
        TOKEN_VALIDITY,
    )
    .await?;
    revoke_all_sessions(&mut *transaction, user_id).await?;
    revoke_owner_bot_tokens(
        &mut transaction,
        user_id,
        None,
        OwnerCredentialChange::PasswordReset,
    )
    .await?;
    record_audit_event(
        &mut transaction,
        AuditEvent {
            actor: None,
            action: "account.password_reset_issued",
            target_type: "identity",
            target_id: user_id.as_uuid(),
            details: json!({ "source": "command_line" }),
        },
    )
    .await?;
    transaction.commit().await?;
    Ok(OperatorPasswordReset {
        link: token.link(public_app_url),
        expires_at_utc,
    })
}

pub async fn request_password_reset(
    pool: &PgPool,
    email: &EmailAddress,
) -> Result<bool, sqlx::Error> {
    repository::insert_password_reset_request(pool, email, REQUEST_VALIDITY).await
}

pub(super) async fn issue_password_reset(
    pool: &PgPool,
    claimed: &ClaimedPasswordResetEmail,
    settings: &PasswordResetEmailSettings,
) -> Result<IssuedPasswordReset, IssuePasswordResetError> {
    let mut transaction = pool.begin().await?;
    repository::lock_email_owner(&mut transaction, claimed.user_id).await?;
    let Some(target) = repository::find_claimed_target(&mut transaction, claimed).await? else {
        return Err(IssuePasswordResetError::NotPending);
    };

    let recipient_hash = settings
        .recipient_hash_key
        .hash_recipient(&target.normalized_address);
    lock_recipient(&mut transaction, &recipient_hash).await?;
    let recent = repository::count_recent_deliveries(
        &mut transaction,
        &recipient_hash,
        settings.limit_window,
    )
    .await?;
    if recent >= i64::from(settings.recipient_limit) {
        return Err(IssuePasswordResetError::LimitReached);
    }

    let token = PasswordResetToken::generate().map_err(IssuePasswordResetError::Random)?;
    repository::record_delivery(&mut transaction, &recipient_hash).await?;
    let expires_at_utc = repository::insert_password_reset_token(
        &mut transaction,
        &token.hash(),
        claimed.user_email_id,
        TOKEN_VALIDITY,
    )
    .await?;
    transaction.commit().await?;

    Ok(IssuedPasswordReset {
        token,
        recipient: target.address,
        username: target.username,
        expires_at_utc,
    })
}

pub(super) async fn reset_password(
    pool: &PgPool,
    password_hasher: &PasswordHasher,
    token: &PasswordResetToken,
    new_password: Password,
) -> Result<IdentityId, ResetPasswordError> {
    let token_hash = token.hash();
    let user_id = repository::find_password_reset_user(pool, &token_hash)
        .await?
        .ok_or(ResetPasswordError::InvalidToken)?;
    let new_hash = password_hasher.hash_password(new_password).await?;

    let mut transaction = pool.begin().await?;
    lock_user(&mut transaction, user_id).await?;
    if !repository::consume_password_reset_token(&mut transaction, &token_hash, user_id).await?
        || !set_password_hash(&mut transaction, user_id, &new_hash).await?
    {
        return Err(ResetPasswordError::InvalidToken);
    }
    repository::invalidate_password_resets(&mut transaction, user_id).await?;
    revoke_all_sessions(&mut *transaction, user_id).await?;
    revoke_owner_bot_tokens(
        &mut transaction,
        user_id,
        Some(user_id),
        OwnerCredentialChange::PasswordReset,
    )
    .await?;
    transaction.commit().await?;
    Ok(user_id)
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use super::*;
    use crate::accounts::{Registration, register_user};

    #[test]
    fn redacts_debug_output() {
        let token = PasswordResetToken::generate().unwrap();

        assert!(!format!("{token:?}").contains(&token.0));
    }

    #[sqlx::test(migrations = "../migrations")]
    async fn hashes_only_for_valid_tokens_and_keeps_them_when_hashing_is_busy(pool: PgPool) {
        let hasher = PasswordHasher::new(NonZeroUsize::MIN, 0, Duration::from_secs(30));
        let registration = Registration::parse(
            "jane",
            None,
            "jane@example.com",
            generate_secret_token().unwrap(),
        )
        .unwrap();
        let user_id = register_user(&pool, &hasher, registration, TOKEN_VALIDITY)
            .await
            .unwrap();
        let email_id = sqlx::query_scalar(
            "UPDATE user_emails SET verified_at = now() WHERE user_id = $1 RETURNING id",
        )
        .bind(user_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        let token = PasswordResetToken::generate().unwrap();
        let mut connection = pool.acquire().await.unwrap();
        repository::insert_password_reset_token(
            &mut connection,
            &token.hash(),
            email_id,
            TOKEN_VALIDITY,
        )
        .await
        .unwrap();
        let unknown = PasswordResetToken::generate().unwrap();
        let new_password = || Password::parse(generate_secret_token().unwrap());

        let occupied = hasher.occupy_all_capacity();
        let unknown = reset_password(&pool, &hasher, &unknown, new_password().unwrap()).await;
        let busy = reset_password(&pool, &hasher, &token, new_password().unwrap()).await;
        drop(occupied);
        let applied = reset_password(&pool, &hasher, &token, new_password().unwrap()).await;

        assert!(matches!(unknown, Err(ResetPasswordError::InvalidToken)));
        assert!(matches!(
            busy,
            Err(ResetPasswordError::PasswordHashing(
                PasswordHashingError::Busy
            ))
        ));
        assert_eq!(applied.unwrap(), user_id);
    }
}
