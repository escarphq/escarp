// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

mod common;

use std::{fs, net::SocketAddr, num::NonZeroUsize, path::PathBuf, time::Duration};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{Request, StatusCode, header::CONTENT_TYPE},
};
use common::token_from;
use escarp_api::{
    accounts::RecipientHashKey,
    app::build_router,
    client_ip::TrustedProxies,
    config::{EmailVerificationConfig, MailConfig, MailTransportConfig, RegistrationConfig},
    mail::Mailer,
    state::AppState,
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const CLIENT: &str = "198.51.100.7";
const PASSWORD: &str = "correct horse battery staple";
const UNLIMITED_REQUESTS: u32 = 1_000;
const TOKEN_LENGTH: usize = 64;
const MAIL_TIMEOUT: Duration = Duration::from_secs(30);

struct TestApp {
    router: Router,
    outbox: PathBuf,
}

impl TestApp {
    fn new(pool: PgPool, verification: EmailVerificationConfig) -> Self {
        let outbox = std::env::temp_dir().join(format!("escarp-mail-{}", Uuid::now_v7()));
        fs::create_dir_all(&outbox).unwrap();
        let mailer = Mailer::from_config(&MailConfig {
            transport: MailTransportConfig::File {
                directory: outbox.clone(),
            },
            sender: Some("Escarp <noreply@escarp.test>".to_owned()),
        })
        .unwrap();
        let registration = RegistrationConfig {
            rate_limit_requests: UNLIMITED_REQUESTS,
            ..RegistrationConfig::default()
        };
        let verification = EmailVerificationConfig {
            recipient_hash_key: Some(RecipientHashKey::from_hex(&"5e".repeat(32)).unwrap()),
            ..verification
        };
        let router = build_router(AppState::new(
            pool,
            &registration,
            &verification,
            TrustedProxies::default(),
            mailer,
        ));
        Self { router, outbox }
    }

    fn with_defaults(pool: PgPool) -> Self {
        Self::new(
            pool,
            EmailVerificationConfig {
                rate_limit_requests: UNLIMITED_REQUESTS,
                ..EmailVerificationConfig::default()
            },
        )
    }

    async fn post(&self, client: &str, path: &str, body: &Value) -> (StatusCode, Value) {
        let mut request = Request::post(path)
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let peer = SocketAddr::new(client.parse().unwrap(), 50_000);
        request.extensions_mut().insert(ConnectInfo(peer));
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    async fn register(&self, username: &str, email: &str) {
        let body = json!({ "username": username, "email": email, "password": PASSWORD });
        let (status, _) = self.post(CLIENT, "/api/v1/auth/register", &body).await;
        assert_eq!(status, StatusCode::ACCEPTED);
    }

    async fn resend(&self, client: &str, username: &str, email: &str) -> (StatusCode, Value) {
        let body = json!({ "username": username, "email": email });
        self.post(client, "/api/v1/auth/email-verification/resend", &body)
            .await
    }

    async fn confirm(&self, token: &str) -> (StatusCode, Value) {
        let body = json!({ "token": token });
        self.post(CLIENT, "/api/v1/auth/email-verification/confirm", &body)
            .await
    }

    fn messages(&self) -> Vec<String> {
        fs::read_dir(&self.outbox)
            .unwrap()
            .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
            .collect()
    }

    // Resend lookups and deliveries each run in order on a single worker, so
    // once the expected message arrives, earlier requests have been handled.
    async fn wait_for_messages(&self, expected: usize) -> Vec<String> {
        let started = tokio::time::Instant::now();
        loop {
            let messages = self.messages();
            if messages.len() >= expected {
                return messages;
            }
            assert!(
                started.elapsed() < MAIL_TIMEOUT,
                "expected {expected} messages"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

impl Drop for TestApp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.outbox);
    }
}

fn sorted_recipients(messages: &[String]) -> Vec<&str> {
    let mut recipients: Vec<_> = messages
        .iter()
        .map(|message| recipient_of(message))
        .collect();
    recipients.sort_unstable();
    recipients
}

fn recipient_of(message: &str) -> &str {
    message
        .lines()
        .find_map(|line| line.strip_prefix("To: "))
        .unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn registration_email_confirms_the_account_once(pool: PgPool) {
    let app = TestApp::with_defaults(pool.clone());
    app.register("jane", "jane@example.com").await;

    let messages = app.wait_for_messages(1).await;
    let token = token_from(&messages[0]);
    let (status, body) = app.confirm(&token).await;
    let (reused_status, reused_body) = app.confirm(&token).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "status": "verified" }));
    assert_eq!(reused_status, StatusCode::BAD_REQUEST);
    assert_eq!(reused_body["error"]["code"], "invalid_token");
    assert!(!reused_body.to_string().contains(&token));
    let verified: bool = sqlx::query_scalar(
        "SELECT user_emails.verified_at IS NOT NULL AND users.verification_deadline IS NULL
         FROM users JOIN user_emails ON user_emails.user_id = users.id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(verified);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_malformed_unknown_and_expired_tokens(pool: PgPool) {
    let app = TestApp::with_defaults(pool.clone());
    app.register("jane", "jane@example.com").await;
    let token = token_from(&app.wait_for_messages(1).await[0]);
    sqlx::query("UPDATE email_verification_tokens SET expires_at = now() - interval '1 second'")
        .execute(&pool)
        .await
        .unwrap();

    for candidate in [
        "not-a-token".to_owned(),
        "0".repeat(TOKEN_LENGTH),
        token.to_uppercase(),
        token,
    ] {
        let (status, body) = app.confirm(&candidate).await;

        assert_eq!(status, StatusCode::BAD_REQUEST, "{candidate}");
        assert_eq!(body["error"]["code"], "invalid_token");
    }

    let (status, body) = app
        .post(
            CLIENT,
            "/api/v1/auth/email-verification/confirm",
            &json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "invalid_request_body");
}

#[sqlx::test(migrations = "../migrations")]
async fn reports_addresses_verified_by_another_account(pool: PgPool) {
    let app = TestApp::with_defaults(pool);
    app.register("jane", "shared@example.com").await;
    app.register("john", "shared@example.com").await;
    let messages = app.wait_for_messages(2).await;

    let (first, _) = app.confirm(&token_from(&messages[0])).await;
    let (second, body) = app.confirm(&token_from(&messages[1])).await;

    assert_eq!(first, StatusCode::OK);
    assert_eq!(second, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], "email_address_taken");
}

#[sqlx::test(migrations = "../migrations")]
async fn resend_responds_identically_whether_or_not_an_account_matches(pool: PgPool) {
    let app = TestApp::with_defaults(pool);
    app.register("jane", "jane@example.com").await;
    app.register("verified", "verified@example.com").await;
    let messages = app.wait_for_messages(2).await;
    let verified_message = messages
        .iter()
        .find(|message| recipient_of(message) == "verified@example.com")
        .unwrap();
    app.confirm(&token_from(verified_message)).await;

    let mut responses = Vec::new();
    for (username, email) in [
        ("jane", "other@example.com"),
        ("nobody", "jane@example.com"),
        ("verified", "verified@example.com"),
        ("jane", "JANE@example.com"),
    ] {
        responses.push(app.resend(CLIENT, username, email).await);
    }

    assert!(
        responses
            .iter()
            .all(|response| *response == (StatusCode::ACCEPTED, json!({ "status": "accepted" })))
    );
    let messages = app.wait_for_messages(3).await;
    assert_eq!(
        sorted_recipients(&messages),
        [
            "jane@example.com",
            "jane@example.com",
            "verified@example.com"
        ]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn delivery_limits_do_not_change_resend_responses(pool: PgPool) {
    let app = TestApp::new(
        pool,
        EmailVerificationConfig {
            rate_limit_requests: UNLIMITED_REQUESTS,
            account_limit: 1,
            ..EmailVerificationConfig::default()
        },
    );
    app.register("jane", "jane@example.com").await;
    app.wait_for_messages(1).await;

    let limited = app.resend(CLIENT, "jane", "jane@example.com").await;
    let unknown = app.resend(CLIENT, "nobody", "nobody@example.com").await;
    app.register("john", "john@example.com").await;

    assert_eq!(limited, unknown);
    assert_eq!(limited.0, StatusCode::ACCEPTED);
    let messages = app.wait_for_messages(2).await;
    assert_eq!(
        sorted_recipients(&messages),
        ["jane@example.com", "john@example.com"]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_verification_requests_per_client(pool: PgPool) {
    let app = TestApp::new(
        pool,
        EmailVerificationConfig {
            rate_limit_requests: 2,
            ..EmailVerificationConfig::default()
        },
    );

    let first = app.resend(CLIENT, "jane", "jane@example.com").await;
    let (second, _) = app.confirm(&"0".repeat(TOKEN_LENGTH)).await;
    let (limited, body) = app.resend(CLIENT, "john", "john@example.com").await;
    let (other_client, _) = app.resend("198.51.100.8", "jane", "jane@example.com").await;

    assert_eq!(first.0, StatusCode::ACCEPTED);
    assert_eq!(second, StatusCode::BAD_REQUEST);
    assert_eq!(limited, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body["error"]["code"], "rate_limited");
    assert_eq!(other_client, StatusCode::ACCEPTED);
}

#[sqlx::test(migrations = "../migrations")]
async fn validates_resend_input(pool: PgPool) {
    let app = TestApp::with_defaults(pool);

    let (username_status, username_body) = app.resend(CLIENT, "a", "jane@example.com").await;
    let (email_status, email_body) = app.resend(CLIENT, "jane", "not-an-email").await;

    assert_eq!(username_status, StatusCode::BAD_REQUEST);
    assert_eq!(username_body["error"]["code"], "invalid_username");
    assert_eq!(email_status, StatusCode::BAD_REQUEST);
    assert_eq!(email_body["error"]["code"], "invalid_email");
}

// A worker blocked on a locked account cannot drain the queue. The full queue
// is reported to every client alike, whether or not its request matches.
#[sqlx::test(migrations = "../migrations")]
async fn reports_a_full_resend_queue_as_service_busy(pool: PgPool) {
    let app = TestApp::new(
        pool.clone(),
        EmailVerificationConfig {
            rate_limit_requests: UNLIMITED_REQUESTS,
            resend_queue_capacity: NonZeroUsize::MIN,
            ..EmailVerificationConfig::default()
        },
    );
    app.register("jane", "jane@example.com").await;
    app.wait_for_messages(1).await;
    let mut lock = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM users FOR UPDATE")
        .execute(&mut *lock)
        .await
        .unwrap();

    let mut statuses = Vec::new();
    for _ in 0..3 {
        statuses.push(app.resend(CLIENT, "jane", "jane@example.com").await.0);
    }
    let (unknown_status, unknown_body) = app.resend(CLIENT, "nobody", "nobody@example.com").await;
    lock.rollback().await.unwrap();

    assert!(statuses.contains(&StatusCode::SERVICE_UNAVAILABLE));
    assert_eq!(unknown_status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(unknown_body["error"]["code"], "service_busy");
}
