// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

mod common;

use std::{fs, net::SocketAddr, path::PathBuf, sync::LazyLock, time::Duration};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{
        HeaderMap, Method, Request, StatusCode,
        header::{CONTENT_TYPE, COOKIE, RETRY_AFTER, SET_COOKIE},
    },
};
use common::{decode_quoted_printable, token_from};
use http_body_util::BodyExt;
use rhemon_api::{
    accounts::{
        EmailAddress, PasswordResetCleanup, PasswordResetEmailDeliveries,
        PasswordResetEmailSettings, RecipientHashKey, clean_up_password_resets,
        deliver_password_reset_emails, request_password_reset,
    },
    app::build_router,
    client_ip::TrustedProxies,
    config::{
        ArticleConfig, EmailVerificationConfig, MailConfig, MailTransportConfig,
        RegistrationConfig, SessionConfig,
    },
    mail::Mailer,
    state::AppState,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const CLIENT: &str = "198.51.100.7";
const EMAIL: &str = "jane@example.com";
const APP_URL: &str = "https://rhemon.test";
const UNLIMITED_REQUESTS: u32 = 1_000;
const WINDOW: Duration = Duration::from_secs(3600);
const WAIT_LIMIT: Duration = Duration::from_secs(30);
const REQUEST_PATH: &str = "/api/v1/auth/password-reset/request";
const CONFIRM_PATH: &str = "/api/v1/auth/password-reset/confirm";

static PASSWORD: LazyLock<String> = LazyLock::new(generate_password);
static NEW_PASSWORD: LazyLock<String> = LazyLock::new(generate_password);
static OTHER_PASSWORD: LazyLock<String> = LazyLock::new(generate_password);
static THIRD_PASSWORD: LazyLock<String> = LazyLock::new(generate_password);

fn generate_password() -> String {
    Uuid::now_v7().to_string()
}

struct Outbox {
    directory: PathBuf,
}

impl Outbox {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!("rhemon-mail-{}", Uuid::now_v7()));
        fs::create_dir_all(&directory).unwrap();
        Self { directory }
    }

    fn mailer(&self) -> Mailer {
        Mailer::from_config(&MailConfig {
            transport: MailTransportConfig::File {
                directory: self.directory.clone(),
            },
            sender: Some("Rhemon <noreply@rhemon.test>".to_owned()),
            reply_to: None,
        })
        .unwrap()
        .unwrap()
    }

    fn reset_messages(&self) -> Vec<String> {
        fs::read_dir(&self.directory)
            .unwrap()
            .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
            .filter(|message| message.contains("Subject: Reset your Rhemon password"))
            .collect()
    }

    async fn wait_for_reset_messages(&self, expected: usize) -> Vec<String> {
        let started = tokio::time::Instant::now();
        loop {
            let messages = self.reset_messages();
            if messages.len() >= expected
                && messages.iter().all(|message| message.contains("</html>"))
            {
                return messages;
            }
            assert!(
                started.elapsed() < WAIT_LIMIT,
                "expected {expected} messages"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

impl Drop for Outbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn failing_mailer() -> Mailer {
    let broken = Outbox::new();
    let mailer = broken.mailer();
    fs::remove_dir_all(&broken.directory).unwrap();
    mailer
}

fn recipient_hash_key() -> RecipientHashKey {
    RecipientHashKey::from_hex(&"5e".repeat(32)).unwrap()
}

fn settings(recipient_limit: u32) -> PasswordResetEmailSettings {
    PasswordResetEmailSettings {
        public_app_url: APP_URL.to_owned(),
        recipient_limit,
        limit_window: WINDOW,
        recipient_hash_key: recipient_hash_key(),
    }
}

fn unlimited_config() -> EmailVerificationConfig {
    EmailVerificationConfig {
        public_app_url: APP_URL.to_owned(),
        rate_limit_requests: UNLIMITED_REQUESTS,
        recipient_hash_key: Some(recipient_hash_key()),
        ..EmailVerificationConfig::default()
    }
}

struct ApiResponse {
    status: StatusCode,
    headers: HeaderMap,
    body: Value,
}

impl ApiResponse {
    fn error_code(&self) -> &str {
        self.body["error"]["code"].as_str().unwrap()
    }
}

struct TestApp {
    router: Router,
    pool: PgPool,
}

impl TestApp {
    fn new(pool: &PgPool, config: &EmailVerificationConfig, mailer: Option<Mailer>) -> Self {
        let registration = RegistrationConfig {
            rate_limit_requests: UNLIMITED_REQUESTS,
            ..RegistrationConfig::default()
        };
        let router = build_router(AppState::new(
            pool.clone(),
            &registration,
            config,
            &SessionConfig::default(),
            &ArticleConfig::default(),
            TrustedProxies::default(),
            mailer,
        ));
        Self {
            router,
            pool: pool.clone(),
        }
    }

    fn without_mail(pool: &PgPool) -> Self {
        Self::new(pool, &unlimited_config(), None)
    }

    async fn send(
        &self,
        method: Method,
        client: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &Value,
    ) -> ApiResponse {
        let mut builder = Request::builder()
            .method(method)
            .uri(path)
            .header(CONTENT_TYPE, "application/json");
        for (name, value) in headers {
            builder = builder.header(*name, *value);
        }
        let mut request = builder.body(Body::from(body.to_string())).unwrap();
        let peer = SocketAddr::new(client.parse().unwrap(), 50_000);
        request.extensions_mut().insert(ConnectInfo(peer));
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        ApiResponse {
            status,
            headers,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        }
    }

    async fn post(&self, path: &str, body: &Value) -> ApiResponse {
        self.send(Method::POST, CLIENT, path, &[], body).await
    }

    async fn register(&self, username: &str, email: &str) {
        let body = json!({ "username": username, "email": email, "password": *PASSWORD });
        let response = self.post("/api/v1/auth/register", &body).await;
        assert_eq!(response.status, StatusCode::ACCEPTED);
    }

    async fn register_verified(&self, username: &str, email: &str) {
        self.register(username, email).await;
        let mut transaction = self.pool.begin().await.unwrap();
        sqlx::query(
            "WITH verified AS (
                 UPDATE user_emails SET verified_at = now()
                 FROM identities
                 WHERE identities.id = user_emails.user_id AND identities.username = $1
                 RETURNING user_emails.user_id
             )
             UPDATE users SET verification_deadline = NULL
             FROM verified WHERE users.id = verified.user_id",
        )
        .bind(username)
        .execute(&mut *transaction)
        .await
        .unwrap();
        transaction.commit().await.unwrap();
    }

    async fn request_reset(&self, email: &str) -> ApiResponse {
        self.post(REQUEST_PATH, &json!({ "email": email })).await
    }

    async fn confirm_reset(&self, token: &str, new_password: &str) -> ApiResponse {
        self.post(
            CONFIRM_PATH,
            &json!({ "token": token, "new_password": new_password }),
        )
        .await
    }

    async fn log_in(&self, password: &str) -> ApiResponse {
        let body = json!({ "identifier": EMAIL, "password": password });
        self.post("/api/v1/auth/login", &body).await
    }

    async fn issue_token(&self) -> String {
        let outbox = Outbox::new();
        assert!(request(&self.pool, EMAIL).await);
        let delivered = deliver(&self.pool, &outbox.mailer(), UNLIMITED_REQUESTS).await;
        assert_eq!(delivered.sent, 1);
        token_from(&outbox.reset_messages()[0])
    }

    async fn count(&self, table: &str) -> i64 {
        let query = match table {
            "tokens" => "SELECT count(*) FROM password_reset_tokens",
            "requests" => "SELECT count(*) FROM password_reset_outbox",
            "deliveries" => "SELECT count(*) FROM password_reset_deliveries",
            "sessions" => "SELECT count(*) FROM sessions",
            other => panic!("unknown table {other}"),
        };
        sqlx::query_scalar(query)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }
}

fn session_cookie(response: &ApiResponse) -> String {
    response.headers[SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned()
}

async fn request(pool: &PgPool, email: &str) -> bool {
    request_password_reset(pool, &EmailAddress::parse(email).unwrap())
        .await
        .unwrap()
}

async fn deliver(
    pool: &PgPool,
    mailer: &Mailer,
    recipient_limit: u32,
) -> PasswordResetEmailDeliveries {
    deliver_password_reset_emails(pool, mailer, &settings(recipient_limit))
        .await
        .unwrap()
}

async fn make_requests_due(pool: &PgPool) {
    sqlx::query("UPDATE password_reset_outbox SET available_at = now()")
        .execute(pool)
        .await
        .unwrap();
}

async fn age_requests(pool: &PgPool) {
    sqlx::query(
        "UPDATE password_reset_outbox
         SET requested_at = now() - interval '30 minutes', available_at = now()",
    )
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn resets_the_password_through_the_emailed_link(pool: PgPool) {
    let outbox = Outbox::new();
    let app = TestApp::new(&pool, &unlimited_config(), Some(outbox.mailer()));
    app.register_verified("jane", "Jane@Example.com").await;
    let session = session_cookie(&app.log_in(&PASSWORD).await);
    app.log_in(&PASSWORD).await;

    let requested = app.request_reset("JANE@example.com").await;
    let messages = outbox.wait_for_reset_messages(1).await;
    let token = token_from(&messages[0]);
    let opened = app
        .send(Method::GET, CLIENT, CONFIRM_PATH, &[], &Value::Null)
        .await;
    let sessions_before_confirmation = app.count("sessions").await;
    let confirmed = app
        .send(
            Method::POST,
            CLIENT,
            CONFIRM_PATH,
            &[(COOKIE.as_str(), &session)],
            &json!({ "token": token, "new_password": *NEW_PASSWORD }),
        )
        .await;

    assert_eq!(requested.status, StatusCode::ACCEPTED);
    assert_eq!(requested.body, json!({ "status": "accepted" }));
    assert_eq!(opened.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(sessions_before_confirmation, 2);
    assert_eq!(confirmed.status, StatusCode::OK);
    assert_eq!(confirmed.body, json!({ "status": "password_reset" }));
    assert!(!confirmed.headers.contains_key(SET_COOKIE));
    assert_eq!(app.count("sessions").await, 0);
    let account = app
        .send(
            Method::GET,
            CLIENT,
            "/api/v1/account",
            &[(COOKIE.as_str(), &session)],
            &Value::Null,
        )
        .await;
    assert_eq!(account.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        app.log_in(&PASSWORD).await.error_code(),
        "invalid_credentials"
    );
    assert_eq!(app.log_in(&NEW_PASSWORD).await.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn sends_a_self_contained_email_and_stores_only_the_token_hash(pool: PgPool) {
    let app = TestApp::without_mail(&pool);
    let outbox = Outbox::new();
    app.register_verified("jane", "Jane@Example.com").await;
    assert!(request(&pool, EMAIL).await);

    let delivered = deliver(&pool, &outbox.mailer(), 5).await;

    assert_eq!(delivered.sent, 1);
    assert_eq!(app.count("requests").await, 0);
    let messages = outbox.reset_messages();
    let token = token_from(&messages[0]);
    let message = decode_quoted_printable(&messages[0]);
    assert!(message.contains("To: Jane@Example.com"));
    assert!(message.contains("Hello jane,"));
    let link = format!("{APP_URL}/reset-password#token={token}");
    assert_eq!(message.matches(&link).count(), 2);
    assert_eq!(message.matches("://").count(), 2);
    assert!(!message.contains("<img"));
    assert!(!message.contains("url("));
    let stored: (Vec<u8>, bool) = sqlx::query_as(
        "SELECT token_hash,
                expires_at BETWEEN now() + interval '29 minutes' AND now() + interval '30 minutes'
         FROM password_reset_tokens",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_ne!(stored.0, token.as_bytes());
    assert!(stored.1);
}

#[sqlx::test(migrations = "../migrations")]
async fn responds_identically_and_only_emails_verified_addresses(pool: PgPool) {
    let outbox = Outbox::new();
    let app = TestApp::new(&pool, &unlimited_config(), Some(outbox.mailer()));
    app.register("unverified", "unverified@example.com").await;
    app.register("impostor", EMAIL).await;
    app.register_verified("jane", EMAIL).await;

    let mut responses = Vec::new();
    for email in ["nobody@example.com", "unverified@example.com", EMAIL] {
        responses.push(app.request_reset(email).await);
    }

    for response in &responses {
        assert_eq!(response.status, StatusCode::ACCEPTED);
        assert_eq!(response.body, responses[0].body);
        assert_eq!(response.headers.len(), responses[0].headers.len());
    }
    let messages = outbox.wait_for_reset_messages(1).await;
    assert_eq!(messages.len(), 1);
    assert!(decode_quoted_printable(&messages[0]).contains("Hello jane,"));
    assert_eq!(app.count("deliveries").await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_malformed_unknown_expired_and_used_tokens(pool: PgPool) {
    let app = TestApp::without_mail(&pool);
    app.register_verified("jane", EMAIL).await;
    let used = app.issue_token().await;
    assert_eq!(
        app.confirm_reset(&used, &NEW_PASSWORD).await.status,
        StatusCode::OK
    );
    let expired = app.issue_token().await;
    sqlx::query("UPDATE password_reset_tokens SET expires_at = now()")
        .execute(&pool)
        .await
        .unwrap();

    for token in ["not-a-token", &"0".repeat(64), &used, &expired] {
        let response = app.confirm_reset(token, &OTHER_PASSWORD).await;

        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{token}");
        assert_eq!(response.error_code(), "invalid_token");
        assert!(!response.body.to_string().contains(token));
    }
    assert_eq!(app.log_in(&NEW_PASSWORD).await.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_tokens_whose_address_is_no_longer_verified(pool: PgPool) {
    let app = TestApp::without_mail(&pool);
    app.register_verified("jane", EMAIL).await;
    let token = app.issue_token().await;
    sqlx::query("UPDATE user_emails SET verified_at = NULL")
        .execute(&pool)
        .await
        .unwrap();

    let response = app.confirm_reset(&token, &NEW_PASSWORD).await;

    assert_eq!(response.error_code(), "invalid_token");
}

#[sqlx::test(migrations = "../migrations")]
async fn invalid_input_keeps_the_token_usable(pool: PgPool) {
    let app = TestApp::without_mail(&pool);
    app.register_verified("jane", EMAIL).await;
    let token = app.issue_token().await;

    let short = app.confirm_reset(&token, "too short").await;
    let long = app.confirm_reset(&token, &"a".repeat(129)).await;
    let missing = app.post(CONFIRM_PATH, &json!({ "token": token })).await;
    let invalid_email = app.request_reset("not-an-email").await;
    let missing_email = app.post(REQUEST_PATH, &json!({})).await;
    let confirmed = app.confirm_reset(&token, &NEW_PASSWORD).await;

    assert_eq!(short.error_code(), "invalid_password");
    assert_eq!(long.error_code(), "invalid_password");
    assert_eq!(missing.error_code(), "invalid_request_body");
    assert_eq!(invalid_email.error_code(), "invalid_email");
    assert_eq!(missing_email.error_code(), "invalid_request_body");
    assert_eq!(confirmed.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn applies_exactly_one_of_several_concurrent_resets(pool: PgPool) {
    let app = TestApp::without_mail(&pool);
    app.register_verified("jane", EMAIL).await;
    let first = app.issue_token().await;
    let second = app.issue_token().await;

    let responses = tokio::join!(
        app.confirm_reset(&first, &NEW_PASSWORD),
        app.confirm_reset(&first, &OTHER_PASSWORD),
        app.confirm_reset(&second, &THIRD_PASSWORD),
    );

    let results = [
        (responses.0, NEW_PASSWORD.as_str()),
        (responses.1, OTHER_PASSWORD.as_str()),
        (responses.2, THIRD_PASSWORD.as_str()),
    ];
    let (applied, rejected): (Vec<_>, Vec<_>) = results
        .iter()
        .partition(|(response, _)| response.status == StatusCode::OK);
    assert_eq!(applied.len(), 1);
    for (response, _) in rejected {
        assert_eq!(response.error_code(), "invalid_token");
    }
    assert_eq!(app.log_in(applied[0].1).await.status, StatusCode::OK);
    assert_eq!(app.count("tokens").await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn a_reset_only_affects_its_own_account(pool: PgPool) {
    let app = TestApp::without_mail(&pool);
    app.register_verified("jane", EMAIL).await;
    app.register_verified("john", "john@example.com").await;
    let johns_login = json!({ "identifier": "john", "password": *PASSWORD });
    app.post("/api/v1/auth/login", &johns_login).await;
    let token = app.issue_token().await;
    assert!(request(&pool, EMAIL).await);
    assert!(request(&pool, "john@example.com").await);

    let confirmed = app.confirm_reset(&token, &NEW_PASSWORD).await;

    assert_eq!(confirmed.status, StatusCode::OK);
    assert_eq!(app.count("requests").await, 1);
    assert_eq!(app.count("sessions").await, 1);
    let john = app.post("/api/v1/auth/login", &johns_login).await;
    assert_eq!(john.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn a_password_change_invalidates_tokens_and_queued_requests(pool: PgPool) {
    let app = TestApp::without_mail(&pool);
    app.register_verified("jane", EMAIL).await;
    let token = app.issue_token().await;
    assert!(request(&pool, EMAIL).await);
    let login = app.log_in(&PASSWORD).await;
    let csrf_token = login.body["csrf_token"].as_str().unwrap();

    let changed = app
        .send(
            Method::POST,
            CLIENT,
            "/api/v1/account/password",
            &[
                (COOKIE.as_str(), &session_cookie(&login)),
                ("x-csrf-token", csrf_token),
            ],
            &json!({ "current_password": *PASSWORD, "new_password": *NEW_PASSWORD }),
        )
        .await;
    let reset = app.confirm_reset(&token, &OTHER_PASSWORD).await;

    assert_eq!(changed.status, StatusCode::OK);
    assert_eq!(reset.error_code(), "invalid_token");
    assert_eq!(app.count("requests").await, 0);
    assert_eq!(app.log_in(&NEW_PASSWORD).await.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn a_delivery_overtaken_by_a_password_change_issues_no_token(pool: PgPool) {
    let app = TestApp::without_mail(&pool);
    let outbox = Outbox::new();
    app.register_verified("jane", EMAIL).await;
    assert!(request(&pool, EMAIL).await);
    let mut password_change = pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM users FOR UPDATE")
        .execute(&mut *password_change)
        .await
        .unwrap();

    let delivery = tokio::spawn({
        let (pool, mailer) = (pool.clone(), outbox.mailer());
        async move { deliver(&pool, &mailer, 5).await }
    });
    let started = tokio::time::Instant::now();
    while !sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (
             SELECT 1 FROM pg_stat_activity
             WHERE datname = current_database() AND wait_event_type = 'Lock'
         )",
    )
    .fetch_one(&pool)
    .await
    .unwrap()
    {
        assert!(started.elapsed() < WAIT_LIMIT);
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    sqlx::query("DELETE FROM password_reset_outbox")
        .execute(&mut *password_change)
        .await
        .unwrap();
    password_change.commit().await.unwrap();

    assert_eq!(delivery.await.unwrap().dropped, 1);
    assert_eq!(app.count("tokens").await, 0);
    assert!(outbox.reset_messages().is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn rolls_back_completely_when_a_reset_fails(pool: PgPool) {
    let app = TestApp::without_mail(&pool);
    app.register_verified("jane", EMAIL).await;
    app.log_in(&PASSWORD).await;
    let token = app.issue_token().await;
    sqlx::raw_sql(
        "CREATE FUNCTION fail_session_deletion() RETURNS trigger LANGUAGE plpgsql
         AS $$ BEGIN RAISE EXCEPTION 'sessions are unavailable'; END $$;
         CREATE TRIGGER fail_session_deletion BEFORE DELETE ON sessions
         FOR EACH ROW EXECUTE FUNCTION fail_session_deletion();",
    )
    .execute(&pool)
    .await
    .unwrap();

    let failed = app.confirm_reset(&token, &NEW_PASSWORD).await;
    let old_password = app.log_in(&PASSWORD).await;
    sqlx::raw_sql("DROP TRIGGER fail_session_deletion ON sessions")
        .execute(&pool)
        .await
        .unwrap();
    let repeated = app.confirm_reset(&token, &NEW_PASSWORD).await;

    assert_eq!(failed.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(!failed.body.to_string().contains("sessions"));
    assert_eq!(old_password.status, StatusCode::OK);
    assert_eq!(repeated.status, StatusCode::OK);
    assert_eq!(app.count("sessions").await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_requests_and_confirmations_per_client(pool: PgPool) {
    let config = EmailVerificationConfig {
        rate_limit_requests: 2,
        ..unlimited_config()
    };
    let app = TestApp::new(&pool, &config, None);
    let unknown_token = "0".repeat(64);

    for _ in 0..2 {
        assert_eq!(app.request_reset(EMAIL).await.status, StatusCode::ACCEPTED);
        assert_eq!(
            app.confirm_reset(&unknown_token, &NEW_PASSWORD)
                .await
                .status,
            StatusCode::BAD_REQUEST
        );
    }
    let limited_request = app.request_reset(EMAIL).await;
    let limited_confirmation = app.confirm_reset(&unknown_token, &NEW_PASSWORD).await;
    let other_client = app
        .send(
            Method::POST,
            "198.51.100.8",
            REQUEST_PATH,
            &[],
            &json!({ "email": EMAIL }),
        )
        .await;

    for limited in [limited_request, limited_confirmation] {
        assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(limited.error_code(), "rate_limited");
        assert!(limited.headers.contains_key(RETRY_AFTER));
    }
    assert_eq!(other_client.status, StatusCode::ACCEPTED);
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_emails_per_recipient_without_changing_responses(pool: PgPool) {
    let app = TestApp::without_mail(&pool);
    let outbox = Outbox::new();
    app.register_verified("jane", EMAIL).await;

    for _ in 0..2 {
        assert!(request(&pool, EMAIL).await);
        assert_eq!(deliver(&pool, &outbox.mailer(), 2).await.sent, 1);
    }
    let limited = app.request_reset(EMAIL).await;
    let unknown = app.request_reset("nobody@example.com").await;
    let started = tokio::time::Instant::now();
    while app.count("requests").await == 0 {
        assert!(started.elapsed() < WAIT_LIMIT);
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let suppressed = deliver(&pool, &outbox.mailer(), 2).await;
    sqlx::query("UPDATE password_reset_deliveries SET created_at = now() - interval '1 hour'")
        .execute(&pool)
        .await
        .unwrap();
    assert!(request(&pool, EMAIL).await);
    let after_window = deliver(&pool, &outbox.mailer(), 2).await;

    assert_eq!(limited.status, unknown.status);
    assert_eq!(limited.body, unknown.body);
    assert_eq!((suppressed.sent, suppressed.dropped), (0, 1));
    assert_eq!(after_window.sent, 1);
    assert_eq!(outbox.reset_messages().len(), 3);
}

#[sqlx::test(migrations = "../migrations")]
async fn repeated_requests_and_concurrent_workers_send_one_email(pool: PgPool) {
    let app = TestApp::without_mail(&pool);
    let outbox = Outbox::new();
    app.register_verified("jane", EMAIL).await;

    assert!(request(&pool, EMAIL).await);
    assert!(!request(&pool, EMAIL).await);
    let mailer = outbox.mailer();
    let (first, second) = tokio::join!(deliver(&pool, &mailer, 5), deliver(&pool, &mailer, 5));

    assert_eq!(first.sent + second.sent, 1);
    assert_eq!(outbox.reset_messages().len(), 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn retries_failed_deliveries_and_allows_a_new_request_after_giving_up(pool: PgPool) {
    let app = TestApp::without_mail(&pool);
    let outbox = Outbox::new();
    app.register_verified("jane", EMAIL).await;
    assert!(request(&pool, EMAIL).await);

    let mut outcomes = Vec::new();
    for _ in 0..3 {
        let deliveries = deliver(&pool, &failing_mailer(), 5).await;
        outcomes.push((deliveries.retried, deliveries.dropped));
        make_requests_due(&pool).await;
    }
    let requested_again = request(&pool, EMAIL).await;
    let failed_again = deliver(&pool, &failing_mailer(), 5).await;
    let not_due = deliver(&pool, &outbox.mailer(), 5).await;
    make_requests_due(&pool).await;
    let recovered = deliver(&pool, &outbox.mailer(), 5).await;

    assert_eq!(outcomes, [(1, 0), (1, 0), (0, 1)]);
    assert!(requested_again);
    assert_eq!(failed_again.retried, 1);
    assert_eq!(not_due, PasswordResetEmailDeliveries::default());
    assert_eq!(recovered.sent, 1);
    let token = token_from(&outbox.reset_messages()[0]);
    assert_eq!(
        app.confirm_reset(&token, &NEW_PASSWORD).await.status,
        StatusCode::OK
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn never_delivers_outdated_requests(pool: PgPool) {
    let app = TestApp::without_mail(&pool);
    let outbox = Outbox::new();
    app.register_verified("jane", EMAIL).await;
    assert!(request(&pool, EMAIL).await);
    age_requests(&pool).await;

    let outdated = deliver(&pool, &outbox.mailer(), 5).await;
    let renewed = request(&pool, EMAIL).await;
    let delivered = deliver(&pool, &outbox.mailer(), 5).await;

    assert_eq!(outdated, PasswordResetEmailDeliveries::default());
    assert!(renewed);
    assert_eq!(delivered.sent, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn cleans_up_only_expired_records(pool: PgPool) {
    let app = TestApp::without_mail(&pool);
    app.register_verified("jane", EMAIL).await;
    app.issue_token().await;
    assert!(request(&pool, EMAIL).await);

    let nothing = clean_up_password_resets(&pool, WINDOW).await.unwrap();
    age_requests(&pool).await;
    sqlx::raw_sql(
        "UPDATE password_reset_tokens SET expires_at = now();
         UPDATE password_reset_deliveries SET created_at = now() - interval '1 hour';",
    )
    .execute(&pool)
    .await
    .unwrap();
    let cleaned = clean_up_password_resets(&pool, WINDOW).await.unwrap();

    assert_eq!(nothing, PasswordResetCleanup::default());
    assert_eq!(
        cleaned,
        PasswordResetCleanup {
            tokens: 1,
            requests: 1,
            deliveries: 1,
        }
    );
}
