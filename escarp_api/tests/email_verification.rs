// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{num::NonZeroUsize, time::Duration};

use escarp_api::accounts::{
    ConfirmEmailVerificationError, EmailVerificationLimits, EmailVerificationToken, IdentityId,
    IssueEmailVerificationError, PasswordHasher, RecipientHashKey, RegisterUserError, Registration,
    confirm_email_verification, issue_email_verification, register_user,
};
use sqlx::PgPool;

const PASSWORD: &str = "correct horse battery staple";
const RESERVATION_PERIOD: Duration = Duration::from_secs(24 * 3600);
const TOKEN_VALIDITY: Duration = Duration::from_secs(3600);
const UNLIMITED: EmailVerificationLimits = EmailVerificationLimits {
    per_recipient: u32::MAX,
    per_account: u32::MAX,
    window: Duration::from_secs(3600),
};
const LOCK_WAIT_TIMEOUT: Duration = Duration::from_secs(10);

fn recipient_hash_key() -> RecipientHashKey {
    RecipientHashKey::from_hex(&"5e".repeat(32)).unwrap()
}

async fn register(
    pool: &PgPool,
    username: &str,
    email: &str,
) -> Result<IdentityId, RegisterUserError> {
    let registration = Registration::parse(username, None, email, PASSWORD.to_owned()).unwrap();
    let hasher = PasswordHasher::new(NonZeroUsize::MIN, 4, Duration::from_secs(5));
    register_user(pool, &hasher, registration, RESERVATION_PERIOD).await
}

async fn issue(pool: &PgPool, user_id: IdentityId) -> EmailVerificationToken {
    issue_email_verification(
        pool,
        user_id,
        &UNLIMITED,
        &recipient_hash_key(),
        TOKEN_VALIDITY,
    )
    .await
    .unwrap()
    .token
}

async fn expire_reservation(pool: &PgPool, id: IdentityId) {
    sqlx::query(
        "UPDATE users SET verification_deadline = now() - interval '1 second' WHERE id = $1",
    )
    .bind(id)
    .execute(pool)
    .await
    .unwrap();
}

#[derive(Debug, PartialEq, Eq, sqlx::FromRow)]
struct VerificationState {
    email_verified: bool,
    reservation_active: bool,
}

async fn verification_state(pool: &PgPool, id: IdentityId) -> Option<VerificationState> {
    sqlx::query_as(
        "SELECT user_emails.verified_at IS NOT NULL AS email_verified,
                users.verification_deadline IS NOT NULL AS reservation_active
         FROM users JOIN user_emails ON user_emails.user_id = users.id
         WHERE users.id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .unwrap()
}

const VERIFIED: VerificationState = VerificationState {
    email_verified: true,
    reservation_active: false,
};
const PENDING: VerificationState = VerificationState {
    email_verified: false,
    reservation_active: true,
};

async fn count_tokens(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM email_verification_tokens")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn wait_until_a_transaction_waits_for_a_lock(pool: &PgPool) {
    let started = tokio::time::Instant::now();
    while started.elapsed() < LOCK_WAIT_TIMEOUT {
        let waiting: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity
             WHERE datname = current_database() AND wait_event_type = 'Lock'",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        if waiting > 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no transaction waited for a lock");
}

#[sqlx::test(migrations = "../migrations")]
async fn confirms_a_pending_registration(pool: PgPool) {
    let id = register(&pool, "jane", "jane@example.com").await.unwrap();
    let token = issue(&pool, id).await;

    let confirmed = confirm_email_verification(&pool, token.as_str()).await;

    assert_eq!(confirmed.unwrap(), id);
    assert_eq!(verification_state(&pool, id).await, Some(VERIFIED));
    assert_eq!(count_tokens(&pool).await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn stores_only_token_hashes(pool: PgPool) {
    let id = register(&pool, "jane", "jane@example.com").await.unwrap();
    let token = issue(&pool, id).await;

    let stored: Vec<u8> = sqlx::query_scalar("SELECT token_hash FROM email_verification_tokens")
        .fetch_one(&pool)
        .await
        .unwrap();

    assert_eq!(stored.len(), 32);
    assert!(!stored.windows(8).any(|window| {
        token
            .as_str()
            .as_bytes()
            .windows(8)
            .any(|part| part == window)
    }));
}

#[sqlx::test(migrations = "../migrations")]
async fn tokens_are_single_use(pool: PgPool) {
    let id = register(&pool, "jane", "jane@example.com").await.unwrap();
    let token = issue(&pool, id).await;
    confirm_email_verification(&pool, token.as_str())
        .await
        .unwrap();

    let second = confirm_email_verification(&pool, token.as_str()).await;

    assert!(matches!(
        second,
        Err(ConfirmEmailVerificationError::InvalidToken)
    ));
}

#[sqlx::test(migrations = "../migrations")]
async fn confirmation_invalidates_other_tokens_of_the_address(pool: PgPool) {
    let id = register(&pool, "jane", "jane@example.com").await.unwrap();
    let first = issue(&pool, id).await;
    let second = issue(&pool, id).await;

    confirm_email_verification(&pool, second.as_str())
        .await
        .unwrap();

    assert!(matches!(
        confirm_email_verification(&pool, first.as_str()).await,
        Err(ConfirmEmailVerificationError::InvalidToken)
    ));
    assert_eq!(count_tokens(&pool).await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn issuing_a_new_token_keeps_earlier_tokens_valid(pool: PgPool) {
    let id = register(&pool, "jane", "jane@example.com").await.unwrap();
    let first = issue(&pool, id).await;
    issue(&pool, id).await;

    assert!(
        confirm_email_verification(&pool, first.as_str())
            .await
            .is_ok()
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_unknown_and_expired_tokens(pool: PgPool) {
    let id = register(&pool, "jane", "jane@example.com").await.unwrap();
    let token = issue(&pool, id).await;
    sqlx::query("UPDATE email_verification_tokens SET expires_at = now() - interval '1 second'")
        .execute(&pool)
        .await
        .unwrap();

    let unknown = confirm_email_verification(&pool, &"0".repeat(64)).await;
    let expired = confirm_email_verification(&pool, token.as_str()).await;

    assert!(matches!(
        unknown,
        Err(ConfirmEmailVerificationError::InvalidToken)
    ));
    assert!(matches!(
        expired,
        Err(ConfirmEmailVerificationError::InvalidToken)
    ));
    assert_eq!(verification_state(&pool, id).await, Some(PENDING));
}

#[sqlx::test(migrations = "../migrations")]
async fn tokens_expire_with_the_reservation(pool: PgPool) {
    let id = register(&pool, "jane", "jane@example.com").await.unwrap();

    let token = issue_email_verification(
        &pool,
        id,
        &UNLIMITED,
        &recipient_hash_key(),
        RESERVATION_PERIOD * 2,
    )
    .await
    .unwrap()
    .token;

    let token_outlives_reservation: bool = sqlx::query_scalar(
        "SELECT email_verification_tokens.expires_at > users.verification_deadline
         FROM email_verification_tokens, users WHERE users.id = $1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!token_outlives_reservation);

    expire_reservation(&pool, id).await;
    assert!(matches!(
        confirm_email_verification(&pool, token.as_str()).await,
        Err(ConfirmEmailVerificationError::InvalidToken)
    ));
    assert_eq!(
        verification_state(&pool, id)
            .await
            .map(|state| state.email_verified),
        Some(false)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn issues_tokens_only_for_pending_accounts(pool: PgPool) {
    let verified = register(&pool, "jane", "jane@example.com").await.unwrap();
    let token = issue(&pool, verified).await;
    confirm_email_verification(&pool, token.as_str())
        .await
        .unwrap();
    let expired = register(&pool, "john", "john@example.com").await.unwrap();
    expire_reservation(&pool, expired).await;

    for id in [verified, expired, IdentityId::generate()] {
        assert!(matches!(
            issue_email_verification(&pool, id, &UNLIMITED, &recipient_hash_key(), TOKEN_VALIDITY)
                .await,
            Err(IssueEmailVerificationError::NotPending)
        ));
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn stale_tokens_cannot_confirm_a_reclaimed_username(pool: PgPool) {
    let reclaimed = register(&pool, "jane", "jane@example.com").await.unwrap();
    let stale_token = issue(&pool, reclaimed).await;
    expire_reservation(&pool, reclaimed).await;
    let successor = register(&pool, "jane", "jane@example.com").await.unwrap();

    let result = confirm_email_verification(&pool, stale_token.as_str()).await;

    assert!(matches!(
        result,
        Err(ConfirmEmailVerificationError::InvalidToken)
    ));
    assert_eq!(verification_state(&pool, reclaimed).await, None);
    assert_eq!(verification_state(&pool, successor).await, Some(PENDING));
    assert_eq!(count_tokens(&pool).await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn tokens_only_confirm_the_account_they_were_issued_for(pool: PgPool) {
    let jane = register(&pool, "jane", "shared@example.com").await.unwrap();
    let john = register(&pool, "john", "shared@example.com").await.unwrap();
    let jane_token = issue(&pool, jane).await;

    confirm_email_verification(&pool, jane_token.as_str())
        .await
        .unwrap();

    assert_eq!(verification_state(&pool, jane).await, Some(VERIFIED));
    assert_eq!(verification_state(&pool, john).await, Some(PENDING));
}

#[sqlx::test(migrations = "../migrations")]
async fn an_address_can_be_verified_by_one_account_only(pool: PgPool) {
    let jane = register(&pool, "jane", "shared@example.com").await.unwrap();
    let john = register(&pool, "john", "Shared@Example.com").await.unwrap();
    let jane_token = issue(&pool, jane).await;
    let john_token = issue(&pool, john).await;
    confirm_email_verification(&pool, jane_token.as_str())
        .await
        .unwrap();

    let result = confirm_email_verification(&pool, john_token.as_str()).await;

    assert!(matches!(
        result,
        Err(ConfirmEmailVerificationError::EmailAddressTaken)
    ));
    assert_eq!(verification_state(&pool, jane).await, Some(VERIFIED));
    assert_eq!(verification_state(&pool, john).await, Some(PENDING));
    assert_eq!(count_tokens(&pool).await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn failed_confirmations_leave_no_partial_state(pool: PgPool) {
    let id = register(&pool, "jane", "jane@example.com").await.unwrap();
    let token = issue(&pool, id).await;
    sqlx::raw_sql(
        "CREATE FUNCTION reject_user_updates() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN RAISE EXCEPTION 'rejected'; END $$;
         CREATE TRIGGER reject_user_updates BEFORE UPDATE ON users
         FOR EACH ROW EXECUTE FUNCTION reject_user_updates();",
    )
    .execute(&pool)
    .await
    .unwrap();

    let failed = confirm_email_verification(&pool, token.as_str()).await;

    assert!(matches!(
        failed,
        Err(ConfirmEmailVerificationError::Database(_))
    ));
    assert_eq!(verification_state(&pool, id).await, Some(PENDING));
    assert_eq!(count_tokens(&pool).await, 1);

    sqlx::query("DROP TRIGGER reject_user_updates ON users")
        .execute(&pool)
        .await
        .unwrap();
    let retried = confirm_email_verification(&pool, token.as_str()).await;
    assert_eq!(retried.unwrap(), id);
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_confirmations_with_one_token_succeed_once(pool: PgPool) {
    let id = register(&pool, "jane", "jane@example.com").await.unwrap();
    let token = issue(&pool, id).await;

    let (first, second) = tokio::join!(
        confirm_email_verification(&pool, token.as_str()),
        confirm_email_verification(&pool, token.as_str()),
    );

    let results = [first, second];
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    assert!(
        results
            .iter()
            .any(|result| matches!(result, Err(ConfirmEmailVerificationError::InvalidToken)))
    );
    assert_eq!(verification_state(&pool, id).await, Some(VERIFIED));
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_confirmations_of_one_address_verify_once(pool: PgPool) {
    let jane = register(&pool, "jane", "shared@example.com").await.unwrap();
    let john = register(&pool, "john", "shared@example.com").await.unwrap();
    let jane_token = issue(&pool, jane).await;
    let john_token = issue(&pool, john).await;

    let (first, second) = tokio::join!(
        confirm_email_verification(&pool, jane_token.as_str()),
        confirm_email_verification(&pool, john_token.as_str()),
    );

    let results = [first, second];
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    assert!(results.iter().any(|result| matches!(
        result,
        Err(ConfirmEmailVerificationError::EmailAddressTaken)
    )));
}

#[sqlx::test(migrations = "../migrations")]
async fn reclamation_waits_for_a_concurrent_verification(pool: PgPool) {
    let id = register(&pool, "jane", "jane@example.com").await.unwrap();
    expire_reservation(&pool, id).await;

    let mut verification = pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM users WHERE id = $1 FOR UPDATE")
        .bind(id)
        .execute(&mut *verification)
        .await
        .unwrap();
    let registration = tokio::spawn({
        let pool = pool.clone();
        async move { register(&pool, "jane", "other@example.com").await }
    });
    wait_until_a_transaction_waits_for_a_lock(&pool).await;
    sqlx::query("UPDATE user_emails SET verified_at = now() WHERE user_id = $1")
        .bind(id)
        .execute(&mut *verification)
        .await
        .unwrap();
    sqlx::query("UPDATE users SET verification_deadline = NULL WHERE id = $1")
        .bind(id)
        .execute(&mut *verification)
        .await
        .unwrap();
    verification.commit().await.unwrap();

    let result = registration.await.unwrap();

    assert!(matches!(result, Err(RegisterUserError::UsernameTaken)));
    assert_eq!(verification_state(&pool, id).await, Some(VERIFIED));
}

#[sqlx::test(migrations = "../migrations")]
async fn verification_waits_for_a_concurrent_reclamation(pool: PgPool) {
    let id = register(&pool, "jane", "jane@example.com").await.unwrap();
    let token = issue(&pool, id).await;

    let mut reclamation = pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM users WHERE id = $1 FOR UPDATE")
        .bind(id)
        .execute(&mut *reclamation)
        .await
        .unwrap();
    let confirmation = tokio::spawn({
        let pool = pool.clone();
        let token = token.as_str().to_owned();
        async move { confirm_email_verification(&pool, &token).await }
    });
    wait_until_a_transaction_waits_for_a_lock(&pool).await;
    sqlx::query("DELETE FROM identities WHERE id = $1")
        .bind(id)
        .execute(&mut *reclamation)
        .await
        .unwrap();
    reclamation.commit().await.unwrap();

    let result = confirmation.await.unwrap();

    assert!(matches!(
        result,
        Err(ConfirmEmailVerificationError::InvalidToken)
    ));
    assert_eq!(count_tokens(&pool).await, 0);
}
