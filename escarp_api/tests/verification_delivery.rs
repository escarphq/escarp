// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

mod common;

use std::{collections::HashSet, fs, num::NonZeroUsize, path::PathBuf, time::Duration};

use common::{decode_quoted_printable, token_from};
use escarp_api::{
    accounts::{
        EmailAddress, EmailVerificationLimits, IdentityId, IssueEmailVerificationError,
        PasswordHasher, RecipientHashKey, Registration, SendVerificationEmailError, Username,
        VerificationEmailDeliveries, VerificationEmailSettings, clean_up_registrations,
        confirm_email_verification, deliver_verification_emails, issue_email_verification,
        register_user, request_verification_email, send_verification_email,
    },
    config::{MailConfig, MailTransportConfig},
    mail::Mailer,
};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

const PASSWORD: &str = "correct horse battery staple";
const RESERVATION_PERIOD: Duration = Duration::from_secs(24 * 3600);
const WINDOW: Duration = Duration::from_secs(3600);
const APP_URL: &str = "https://escarp.test";

struct Outbox {
    directory: PathBuf,
}

impl Outbox {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!("escarp-mail-{}", Uuid::now_v7()));
        fs::create_dir_all(&directory).unwrap();
        Self { directory }
    }

    fn mailer(&self) -> Mailer {
        mailer_for(self.directory.clone())
    }

    fn messages(&self) -> Vec<String> {
        fs::read_dir(&self.directory)
            .unwrap()
            .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
            .collect()
    }
}

impl Drop for Outbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn recipient_hash_key() -> RecipientHashKey {
    RecipientHashKey::from_hex(&"5e".repeat(32)).unwrap()
}

fn mailer_for(directory: PathBuf) -> Mailer {
    Mailer::from_config(&MailConfig {
        transport: MailTransportConfig::File { directory },
        sender: Some("Escarp <noreply@escarp.test>".to_owned()),
    })
    .unwrap()
    .unwrap()
}

fn settings(per_recipient: u32, per_account: u32) -> VerificationEmailSettings {
    VerificationEmailSettings {
        public_app_url: APP_URL.to_owned(),
        limits: limits(per_recipient, per_account),
        recipient_hash_key: recipient_hash_key(),
        token_validity: RESERVATION_PERIOD,
    }
}

fn limits(per_recipient: u32, per_account: u32) -> EmailVerificationLimits {
    EmailVerificationLimits {
        per_recipient,
        per_account,
        window: WINDOW,
    }
}

async fn register(pool: &PgPool, username: &str, email: &str) -> IdentityId {
    let registration = Registration::parse(username, None, email, PASSWORD.to_owned()).unwrap();
    let hasher = PasswordHasher::new(NonZeroUsize::MIN, 16, Duration::from_secs(30));
    register_user(pool, &hasher, registration, RESERVATION_PERIOD)
        .await
        .unwrap()
}

async fn queued_attempts(pool: &PgPool, id: IdentityId) -> Option<i32> {
    sqlx::query_scalar("SELECT attempts FROM email_verification_outbox WHERE user_id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await
        .unwrap()
}

async fn count_queued(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM email_verification_outbox")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn make_queued_emails_due(pool: &PgPool) {
    sqlx::query("UPDATE email_verification_outbox SET available_at = now()")
        .execute(pool)
        .await
        .unwrap();
}

async fn request(pool: &PgPool, username: &str, email: &str) -> bool {
    let username = Username::parse(username).unwrap();
    let email = EmailAddress::parse(email).unwrap();
    request_verification_email(pool, &username, &email)
        .await
        .unwrap()
}

async fn deliver(
    pool: &PgPool,
    mailer: &Mailer,
    settings: &VerificationEmailSettings,
) -> VerificationEmailDeliveries {
    deliver_verification_emails(pool, mailer, settings)
        .await
        .unwrap()
}

fn sent(count: u32) -> VerificationEmailDeliveries {
    VerificationEmailDeliveries {
        sent: count,
        ..VerificationEmailDeliveries::default()
    }
}

fn failing_mailer() -> Mailer {
    let broken = Outbox::new();
    let mailer = broken.mailer();
    fs::remove_dir_all(&broken.directory).unwrap();
    mailer
}

async fn count_deliveries(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM email_verification_deliveries")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn sends_a_link_that_confirms_the_account(pool: PgPool) {
    let outbox = Outbox::new();
    let id = register(&pool, "jane", "Jane@Example.com").await;

    send_verification_email(&pool, &outbox.mailer(), id, &settings(5, 3))
        .await
        .unwrap();

    let messages = outbox.messages();
    assert_eq!(messages.len(), 1);
    let message = &decode_quoted_printable(&messages[0]);
    assert!(message.contains("To: Jane@Example.com"));
    assert!(message.contains("Subject: Confirm your email address for Escarp"));
    assert!(message.contains("Hello jane,"));
    assert!(message.contains(&format!("{APP_URL}/verify-email#token=")));
    assert!(message.contains(r#"<a href="https://escarp.test/verify-email#token="#));
    let confirmed = confirm_email_verification(&pool, &token_from(&messages[0])).await;
    assert_eq!(confirmed.unwrap(), id);
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_emails_per_account(pool: PgPool) {
    let outbox = Outbox::new();
    let id = register(&pool, "jane", "jane@example.com").await;
    let settings = settings(10, 2);

    for _ in 0..2 {
        send_verification_email(&pool, &outbox.mailer(), id, &settings)
            .await
            .unwrap();
    }
    let third = send_verification_email(&pool, &outbox.mailer(), id, &settings).await;

    assert!(matches!(
        third,
        Err(SendVerificationEmailError::Issue(
            IssueEmailVerificationError::LimitReached
        ))
    ));
    assert_eq!(outbox.messages().len(), 2);
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_emails_per_recipient_across_accounts(pool: PgPool) {
    let outbox = Outbox::new();
    let settings = settings(2, 10);
    let mut accounts = Vec::new();
    for username in ["jane", "john", "jack"] {
        accounts.push(register(&pool, username, "shared@example.com").await);
    }

    let mut results = Vec::new();
    for id in accounts {
        results.push(send_verification_email(&pool, &outbox.mailer(), id, &settings).await);
    }

    assert!(results[0].is_ok() && results[1].is_ok());
    assert!(matches!(
        results[2],
        Err(SendVerificationEmailError::Issue(
            IssueEmailVerificationError::LimitReached
        ))
    ));
    assert_eq!(outbox.messages().len(), 2);
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_requests_cannot_exceed_the_limits(pool: PgPool) {
    let mut accounts = Vec::new();
    for index in 0..4 {
        accounts.push(register(&pool, &format!("user{index}"), "shared@example.com").await);
    }
    let limits = limits(3, 10);

    let mut requests = Vec::new();
    for _ in 0..3 {
        for &id in &accounts {
            let pool = pool.clone();
            requests.push(tokio::spawn(async move {
                issue_email_verification(
                    &pool,
                    id,
                    &limits,
                    &recipient_hash_key(),
                    RESERVATION_PERIOD,
                )
                .await
            }));
        }
    }
    let mut issued = 0;
    for request in requests {
        match request.await.unwrap() {
            Ok(_) => issued += 1,
            Err(IssueEmailVerificationError::LimitReached) => {}
            Err(error) => panic!("unexpected error: {error}"),
        }
    }

    assert_eq!(issued, 3);
    assert_eq!(count_deliveries(&pool).await, 3);
}

#[sqlx::test(migrations = "../migrations")]
async fn failed_deliveries_count_against_the_limits(pool: PgPool) {
    let id = register(&pool, "jane", "jane@example.com").await;
    let broken = Outbox::new();
    let failing = broken.mailer();
    fs::remove_dir_all(&broken.directory).unwrap();
    let settings = settings(10, 1);

    let failed = send_verification_email(&pool, &failing, id, &settings).await;
    let retried = send_verification_email(&pool, &Outbox::new().mailer(), id, &settings).await;

    assert!(matches!(
        failed,
        Err(SendVerificationEmailError::Delivery(_))
    ));
    assert!(matches!(
        retried,
        Err(SendVerificationEmailError::Issue(
            IssueEmailVerificationError::LimitReached
        ))
    ));
    let pending: bool = sqlx::query_scalar(
        "SELECT users.verification_deadline > now() AND user_emails.verified_at IS NULL
         FROM users JOIN user_emails ON user_emails.user_id = users.id
         WHERE users.id = $1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(pending);
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_apply_within_the_window_only(pool: PgPool) {
    let id = register(&pool, "jane", "jane@example.com").await;
    let limits = limits(1, 1);
    issue_email_verification(
        &pool,
        id,
        &limits,
        &recipient_hash_key(),
        RESERVATION_PERIOD,
    )
    .await
    .unwrap();

    sqlx::query("UPDATE email_verification_deliveries SET created_at = now() - interval '2 hours'")
        .execute(&pool)
        .await
        .unwrap();

    assert!(
        issue_email_verification(
            &pool,
            id,
            &limits,
            &recipient_hash_key(),
            RESERVATION_PERIOD
        )
        .await
        .is_ok()
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_survive_account_deletion(pool: PgPool) {
    let first = register(&pool, "jane", "victim@example.com").await;
    let limits = limits(1, 10);
    issue_email_verification(
        &pool,
        first,
        &limits,
        &recipient_hash_key(),
        RESERVATION_PERIOD,
    )
    .await
    .unwrap();
    sqlx::query("DELETE FROM identities WHERE id = $1")
        .bind(first)
        .execute(&pool)
        .await
        .unwrap();
    let second = register(&pool, "john", "victim@example.com").await;

    let result = issue_email_verification(
        &pool,
        second,
        &limits,
        &recipient_hash_key(),
        RESERVATION_PERIOD,
    )
    .await;

    assert!(matches!(
        result,
        Err(IssueEmailVerificationError::LimitReached)
    ));
}

#[sqlx::test(migrations = "../migrations")]
async fn does_not_send_to_accounts_without_pending_verification(pool: PgPool) {
    let outbox = Outbox::new();
    let settings = settings(10, 10);
    let verified = register(&pool, "jane", "jane@example.com").await;
    send_verification_email(&pool, &outbox.mailer(), verified, &settings)
        .await
        .unwrap();
    confirm_email_verification(&pool, &token_from(&outbox.messages()[0]))
        .await
        .unwrap();
    let expired = register(&pool, "john", "john@example.com").await;
    sqlx::query("UPDATE users SET verification_deadline = now() WHERE id = $1")
        .bind(expired)
        .execute(&pool)
        .await
        .unwrap();

    for id in [verified, expired, IdentityId::generate()] {
        let result = send_verification_email(&pool, &outbox.mailer(), id, &settings).await;

        assert!(matches!(
            result,
            Err(SendVerificationEmailError::Issue(
                IssueEmailVerificationError::NotPending
            ))
        ));
    }
    assert_eq!(outbox.messages().len(), 1);
}

// No worker runs during registration; the queued email survives in the
// database just as it would survive a restart.
#[sqlx::test(migrations = "../migrations")]
async fn registration_queues_a_durable_verification_email(pool: PgPool) {
    let id = register(&pool, "jane", "jane@example.com").await;
    assert_eq!(queued_attempts(&pool, id).await, Some(0));
    let outbox = Outbox::new();

    let deliveries = deliver(&pool, &outbox.mailer(), &settings(5, 3)).await;

    assert_eq!(deliveries, sent(1));
    assert_eq!(queued_attempts(&pool, id).await, None);
    let messages = outbox.messages();
    assert_eq!(messages.len(), 1);
    confirm_email_verification(&pool, &token_from(&messages[0]))
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn retries_failed_deliveries_and_counts_every_attempt(pool: PgPool) {
    let id = register(&pool, "jane", "jane@example.com").await;
    let settings = settings(10, 10);
    let outbox = Outbox::new();

    let failed = deliver(&pool, &failing_mailer(), &settings).await;
    let before_retry_delay = deliver(&pool, &outbox.mailer(), &settings).await;
    make_queued_emails_due(&pool).await;
    let retried = deliver(&pool, &outbox.mailer(), &settings).await;

    assert_eq!(
        failed,
        VerificationEmailDeliveries {
            retried: 1,
            ..VerificationEmailDeliveries::default()
        }
    );
    assert_eq!(before_retry_delay, VerificationEmailDeliveries::default());
    assert_eq!(retried, sent(1));
    assert_eq!(queued_attempts(&pool, id).await, None);
    assert_eq!(outbox.messages().len(), 1);
    assert_eq!(count_deliveries(&pool).await, 2);
}

#[sqlx::test(migrations = "../migrations")]
async fn gives_up_after_repeated_failures_without_blocking_new_requests(pool: PgPool) {
    let id = register(&pool, "jane", "jane@example.com").await;
    let settings = settings(10, 10);
    let failing = failing_mailer();
    let mut failures = VerificationEmailDeliveries::default();

    for _ in 0..4 {
        make_queued_emails_due(&pool).await;
        let deliveries = deliver(&pool, &failing, &settings).await;
        failures.retried += deliveries.retried;
        failures.dropped += deliveries.dropped;
    }
    let requested = request(&pool, "jane", "jane@example.com").await;
    let outbox = Outbox::new();
    let delivered = deliver(&pool, &outbox.mailer(), &settings).await;

    assert_eq!(failures.retried, 3);
    assert_eq!(failures.dropped, 1);
    assert!(requested);
    assert_eq!(delivered, sent(1));
    assert_eq!(queued_attempts(&pool, id).await, None);
    confirm_email_verification(&pool, &token_from(&outbox.messages()[0]))
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn suppressed_and_settled_requests_leave_the_outbox(pool: PgPool) {
    let id = register(&pool, "jane", "jane@example.com").await;
    let settings = settings(10, 1);
    let outbox = Outbox::new();
    deliver(&pool, &outbox.mailer(), &settings).await;

    let requested = request(&pool, "jane", "jane@example.com").await;
    let limited = deliver(&pool, &outbox.mailer(), &settings).await;
    confirm_email_verification(&pool, &token_from(&outbox.messages()[0]))
        .await
        .unwrap();
    let after_verification = request(&pool, "jane", "jane@example.com").await;

    assert!(requested);
    assert_eq!(
        limited,
        VerificationEmailDeliveries {
            dropped: 1,
            ..VerificationEmailDeliveries::default()
        }
    );
    assert!(!after_verification);
    assert_eq!(queued_attempts(&pool, id).await, None);
    assert_eq!(outbox.messages().len(), 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn repeated_requests_collapse_into_one_delivery(pool: PgPool) {
    register(&pool, "jane", "jane@example.com").await;
    let outbox = Outbox::new();

    let requests = [
        request(&pool, "jane", "jane@example.com").await,
        request(&pool, "jane", "JANE@example.com").await,
    ];
    let deliveries = deliver(&pool, &outbox.mailer(), &settings(10, 10)).await;

    assert_eq!(requests, [false, false]);
    assert_eq!(deliveries, sent(1));
    assert_eq!(outbox.messages().len(), 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn ignores_requests_without_a_matching_pending_registration(pool: PgPool) {
    register(&pool, "jane", "jane@example.com").await;
    deliver(&pool, &Outbox::new().mailer(), &settings(10, 10)).await;

    let requests = [
        request(&pool, "jane", "other@example.com").await,
        request(&pool, "john", "jane@example.com").await,
    ];

    assert_eq!(requests, [false, false]);
    assert_eq!(count_queued(&pool).await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_workers_deliver_each_email_once(pool: PgPool) {
    for index in 0..6 {
        register(
            &pool,
            &format!("user{index}"),
            &format!("user{index}@example.com"),
        )
        .await;
    }
    let outbox = Outbox::new();
    let settings = settings(10, 10);

    let workers: Vec<_> = (0..3)
        .map(|_| {
            let pool = pool.clone();
            let mailer = outbox.mailer();
            let settings = settings.clone();
            tokio::spawn(async move { deliver(&pool, &mailer, &settings).await })
        })
        .collect();
    let mut delivered = 0;
    for worker in workers {
        delivered += worker.await.unwrap().sent;
    }

    assert_eq!(delivered, 6);
    let messages = outbox.messages();
    let recipients: HashSet<_> = messages
        .iter()
        .filter_map(|message| message.lines().find_map(|line| line.strip_prefix("To: ")))
        .collect();
    assert_eq!(messages.len(), 6);
    assert_eq!(recipients.len(), 6);
    assert_eq!(count_queued(&pool).await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn cleanup_removes_queued_emails_of_expired_registrations(pool: PgPool) {
    let id = register(&pool, "jane", "jane@example.com").await;
    sqlx::query("UPDATE users SET verification_deadline = now() WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();

    clean_up_registrations(&pool, WINDOW).await.unwrap();

    assert_eq!(count_queued(&pool).await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn recipient_limits_are_keyed_by_the_configured_secret(pool: PgPool) {
    let first = register(&pool, "jane", "shared@example.com").await;
    let second = register(&pool, "john", "shared@example.com").await;
    let limits = limits(1, 10);
    let rotated = RecipientHashKey::from_hex(&"a7".repeat(32)).unwrap();

    issue_email_verification(
        &pool,
        first,
        &limits,
        &recipient_hash_key(),
        RESERVATION_PERIOD,
    )
    .await
    .unwrap();
    let same_key = issue_email_verification(
        &pool,
        second,
        &limits,
        &recipient_hash_key(),
        RESERVATION_PERIOD,
    )
    .await;
    let new_key =
        issue_email_verification(&pool, second, &limits, &rotated, RESERVATION_PERIOD).await;

    assert!(matches!(
        same_key,
        Err(IssueEmailVerificationError::LimitReached)
    ));
    assert!(new_key.is_ok());
    let hashes: Vec<Vec<u8>> =
        sqlx::query_scalar("SELECT recipient_hash FROM email_verification_deliveries")
            .fetch_all(&pool)
            .await
            .unwrap();
    let unkeyed = Sha256::digest(b"shared@example.com");
    assert_eq!(hashes.len(), 2);
    assert_ne!(hashes[0], hashes[1]);
    assert!(
        hashes
            .iter()
            .all(|hash| hash.as_slice() != unkeyed.as_slice())
    );
}
