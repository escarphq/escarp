// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{num::NonZeroUsize, time::Duration};

use rhemon_api::accounts::{
    EmailVerificationLimits, IdentityId, PasswordHasher, RecipientHashKey, Registration,
    RegistrationCleanup, clean_up_registrations, confirm_email_verification,
    issue_email_verification, register_user,
};
use sqlx::PgPool;

const PASSWORD: &str = "correct horse battery staple";
const RESERVATION_PERIOD: Duration = Duration::from_secs(24 * 3600);
const RETENTION: Duration = Duration::from_secs(3600);
const LIMITS: EmailVerificationLimits = EmailVerificationLimits {
    per_recipient: 10,
    per_account: 10,
    window: RETENTION,
};
const CLEANUP_TIMEOUT: Duration = Duration::from_secs(10);

fn recipient_hash_key() -> RecipientHashKey {
    RecipientHashKey::from_hex(&"5e".repeat(32)).unwrap()
}

async fn register(pool: &PgPool, username: &str, email: &str) -> IdentityId {
    let registration = Registration::parse(username, None, email, PASSWORD.to_owned()).unwrap();
    let hasher = PasswordHasher::new(NonZeroUsize::MIN, 16, Duration::from_secs(30));
    register_user(pool, &hasher, registration, RESERVATION_PERIOD)
        .await
        .unwrap()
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

async fn identity_exists(pool: &PgPool, id: IdentityId) -> bool {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM identities WHERE id = $1)")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn count(pool: &PgPool, table: &str) -> i64 {
    let query = match table {
        "identities" => "SELECT count(*) FROM identities",
        "user_emails" => "SELECT count(*) FROM user_emails",
        "password_credentials" => "SELECT count(*) FROM password_credentials",
        "email_verification_tokens" => "SELECT count(*) FROM email_verification_tokens",
        "email_verification_deliveries" => "SELECT count(*) FROM email_verification_deliveries",
        other => panic!("unknown table {other}"),
    };
    sqlx::query_scalar(query).fetch_one(pool).await.unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_only_expired_unverified_registrations(pool: PgPool) {
    let expired = register(&pool, "expired", "expired@example.com").await;
    expire_reservation(&pool, expired).await;
    let pending = register(&pool, "pending", "pending@example.com").await;
    let verified = register(&pool, "verified", "verified@example.com").await;
    let token = issue_email_verification(
        &pool,
        verified,
        &LIMITS,
        &recipient_hash_key(),
        RESERVATION_PERIOD,
    )
    .await
    .unwrap()
    .token;
    confirm_email_verification(&pool, token.as_str())
        .await
        .unwrap();
    let legacy = register(&pool, "legacy", "legacy@example.com").await;
    sqlx::query("UPDATE users SET verification_deadline = NULL WHERE id = $1")
        .bind(legacy)
        .execute(&pool)
        .await
        .unwrap();
    let verified_late = register(&pool, "late", "late@example.com").await;
    sqlx::query("UPDATE user_emails SET verified_at = now() WHERE user_id = $1;")
        .bind(verified_late)
        .execute(&pool)
        .await
        .unwrap();
    expire_reservation(&pool, verified_late).await;

    let cleanup = clean_up_registrations(&pool, RETENTION).await.unwrap();

    assert_eq!(cleanup.registrations, 1);
    assert!(!identity_exists(&pool, expired).await);
    for kept in [pending, verified, legacy, verified_late] {
        assert!(identity_exists(&pool, kept).await);
    }
    assert_eq!(count(&pool, "identities").await, 4);
    assert_eq!(count(&pool, "user_emails").await, 4);
    assert_eq!(count(&pool, "password_credentials").await, 4);
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_expired_tokens_and_old_delivery_records(pool: PgPool) {
    let id = register(&pool, "jane", "jane@example.com").await;
    for _ in 0..2 {
        issue_email_verification(
            &pool,
            id,
            &LIMITS,
            &recipient_hash_key(),
            RESERVATION_PERIOD,
        )
        .await
        .unwrap();
    }
    sqlx::query(
        "UPDATE email_verification_tokens SET expires_at = now() - interval '1 second'
         WHERE token_hash = (SELECT min(token_hash) FROM email_verification_tokens)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE email_verification_deliveries SET created_at = now() - interval '2 hours'
         WHERE id = (SELECT min(id) FROM email_verification_deliveries)",
    )
    .execute(&pool)
    .await
    .unwrap();

    let cleanup = clean_up_registrations(&pool, RETENTION).await.unwrap();

    assert_eq!(
        cleanup,
        RegistrationCleanup {
            registrations: 0,
            tokens: 1,
            deliveries: 1,
            erased_invitations: 0,
        }
    );
    assert_eq!(count(&pool, "email_verification_tokens").await, 1);
    assert_eq!(count(&pool, "email_verification_deliveries").await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_large_backlogs_in_batches(pool: PgPool) {
    sqlx::raw_sql(
        "WITH created AS (
             INSERT INTO identities (id, kind, username)
             SELECT gen_random_uuid(), 'user', 'expired' || n FROM generate_series(1, 250) AS n
             RETURNING id, username
         ), users_created AS (
             INSERT INTO users (id, verification_deadline)
             SELECT id, now() - interval '1 hour' FROM created
             RETURNING id
         )
         INSERT INTO user_emails (id, user_id, address, normalized_address, is_primary)
         SELECT gen_random_uuid(), id, id || '@example.com', id || '@example.com', true
         FROM users_created",
    )
    .execute(&pool)
    .await
    .unwrap();

    let cleanup = clean_up_registrations(&pool, RETENTION).await.unwrap();

    assert_eq!(cleanup.registrations, 250);
    assert_eq!(count(&pool, "identities").await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn skips_registrations_locked_by_a_concurrent_verification(pool: PgPool) {
    let id = register(&pool, "jane", "jane@example.com").await;
    expire_reservation(&pool, id).await;
    let mut verification = pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM users WHERE id = $1 FOR UPDATE")
        .bind(id)
        .execute(&mut *verification)
        .await
        .unwrap();

    let cleanup = tokio::time::timeout(CLEANUP_TIMEOUT, clean_up_registrations(&pool, RETENTION))
        .await
        .unwrap()
        .unwrap();

    assert_eq!(cleanup.registrations, 0);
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

    let after_verification = clean_up_registrations(&pool, RETENTION).await.unwrap();
    assert_eq!(after_verification.registrations, 0);
    assert!(identity_exists(&pool, id).await);
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_cleanup_and_registration_reclaim_the_username_once(pool: PgPool) {
    let expired = register(&pool, "jane", "jane@example.com").await;
    expire_reservation(&pool, expired).await;

    let registration =
        Registration::parse("jane", None, "new@example.com", PASSWORD.to_owned()).unwrap();
    let hasher = PasswordHasher::new(NonZeroUsize::MIN, 16, Duration::from_secs(30));
    let (registered, cleanup) = tokio::join!(
        register_user(&pool, &hasher, registration, RESERVATION_PERIOD),
        clean_up_registrations(&pool, RETENTION),
    );

    let successor = registered.unwrap();
    cleanup.unwrap();
    assert!(!identity_exists(&pool, expired).await);
    assert!(identity_exists(&pool, successor).await);
    assert_eq!(count(&pool, "identities").await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn tokens_of_removed_registrations_cannot_confirm_successors(pool: PgPool) {
    let expired = register(&pool, "jane", "jane@example.com").await;
    let stale = issue_email_verification(
        &pool,
        expired,
        &LIMITS,
        &recipient_hash_key(),
        RESERVATION_PERIOD,
    )
    .await
    .unwrap()
    .token;
    expire_reservation(&pool, expired).await;
    clean_up_registrations(&pool, RETENTION).await.unwrap();
    let successor = register(&pool, "jane", "jane@example.com").await;

    let result = confirm_email_verification(&pool, stale.as_str()).await;

    assert!(result.is_err());
    let verified: bool =
        sqlx::query_scalar("SELECT verified_at IS NOT NULL FROM user_emails WHERE user_id = $1")
            .bind(successor)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(!verified);
}
