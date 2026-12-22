// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{net::SocketAddr, sync::LazyLock};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{
        Method, Request, StatusCode,
        header::{CONTENT_TYPE, COOKIE, SET_COOKIE},
    },
};
use http_body_util::BodyExt;
use rhemon_api::{
    accounts::{
        OperatorPasswordResetError, OperatorVerification, VerifyAccountError,
        issue_password_reset_by_operator, verify_account_by_operator,
    },
    app::build_router,
    client_ip::TrustedProxies,
    config::{ArticleConfig, EmailVerificationConfig, RegistrationConfig, SessionConfig},
    state::AppState,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const CLIENT: &str = "198.51.100.7";
const APP_URL: &str = "https://rhemon.test";
const UNLIMITED_REQUESTS: u32 = 1_000;
const LINK_PREFIX: &str = "https://rhemon.test/reset-password#token=";

static PASSWORD: LazyLock<String> = LazyLock::new(|| Uuid::now_v7().to_string());
static NEW_PASSWORD: LazyLock<String> = LazyLock::new(|| Uuid::now_v7().to_string());

struct ApiResponse {
    status: StatusCode,
    cookie: Option<String>,
    body: Value,
}

struct TestApp {
    router: Router,
    pool: PgPool,
}

impl TestApp {
    fn new(pool: &PgPool) -> Self {
        let registration = RegistrationConfig {
            rate_limit_requests: UNLIMITED_REQUESTS,
            ..RegistrationConfig::default()
        };
        let email_verification = EmailVerificationConfig {
            public_app_url: APP_URL.to_owned(),
            rate_limit_requests: UNLIMITED_REQUESTS,
            ..EmailVerificationConfig::default()
        };
        let router = build_router(AppState::new(
            pool.clone(),
            &registration,
            &email_verification,
            &SessionConfig::default(),
            &ArticleConfig::default(),
            TrustedProxies::default(),
            None,
        ));
        Self {
            router,
            pool: pool.clone(),
        }
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        cookie: Option<&str>,
        body: &Value,
    ) -> ApiResponse {
        let mut builder = Request::builder()
            .method(method)
            .uri(path)
            .header(CONTENT_TYPE, "application/json");
        if let Some(cookie) = cookie {
            builder = builder.header(COOKIE, cookie);
        }
        let mut request = builder.body(Body::from(body.to_string())).unwrap();
        let peer = SocketAddr::new(CLIENT.parse().unwrap(), 50_000);
        request.extensions_mut().insert(ConnectInfo(peer));
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let cookie = response.headers().get(SET_COOKIE).map(|value| {
            value
                .to_str()
                .unwrap()
                .split(';')
                .next()
                .unwrap()
                .to_owned()
        });
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        ApiResponse {
            status,
            cookie,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        }
    }

    async fn register(&self, username: &str, email: &str) {
        let body = json!({ "username": username, "email": email, "password": *PASSWORD });
        let response = self
            .send(Method::POST, "/api/v1/auth/register", None, &body)
            .await;
        assert_eq!(response.status, StatusCode::ACCEPTED, "{}", response.body);
    }

    async fn log_in(&self, username: &str, password: &str) -> ApiResponse {
        let body = json!({ "identifier": username, "password": password });
        self.send(Method::POST, "/api/v1/auth/login", None, &body)
            .await
    }

    async fn audit_entries(&self, action: &str) -> Vec<(Option<Uuid>, Uuid, Value)> {
        sqlx::query_as(
            "SELECT actor_id, target_id, details FROM audit_log_entries WHERE action = $1",
        )
        .bind(action)
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }

    async fn identity_id(&self, username: &str) -> Uuid {
        sqlx::query_scalar("SELECT id FROM identities WHERE username = $1")
            .bind(username)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn count(&self, query: &str) -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(query.to_owned()))
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }
}

fn token_of(link: &str) -> &str {
    link.strip_prefix(LINK_PREFIX).unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn verifies_a_pending_registration_once(pool: PgPool) {
    let app = TestApp::new(&pool);
    app.register("jane", "jane@example.com").await;
    assert_eq!(
        app.log_in("jane", &PASSWORD).await.body["error"]["code"],
        "email_not_verified"
    );

    let verified = verify_account_by_operator(&pool, "Jane").await.unwrap();
    let repeated = verify_account_by_operator(&pool, "jane").await.unwrap();

    assert_eq!(verified, OperatorVerification::Verified);
    assert_eq!(repeated, OperatorVerification::AlreadyVerified);
    assert_eq!(app.log_in("jane", &PASSWORD).await.status, StatusCode::OK);
    assert_eq!(
        app.count("SELECT count(*) FROM email_verification_tokens")
            .await,
        0
    );
    assert_eq!(
        app.count("SELECT count(*) FROM users WHERE verification_deadline IS NOT NULL")
            .await,
        0
    );
    let entries = app.audit_entries("account.verified").await;
    assert_eq!(
        entries,
        vec![(
            None,
            app.identity_id("jane").await,
            json!({ "source": "command_line" })
        )]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn refuses_unknown_expired_and_taken_registrations(pool: PgPool) {
    let app = TestApp::new(&pool);
    app.register("jane", "shared@example.com").await;
    app.register("john", "shared@example.com").await;
    app.register("late", "late@example.com").await;
    sqlx::query(
        "UPDATE users SET verification_deadline = now() - interval '1 minute'
         FROM identities WHERE identities.id = users.id AND identities.username = 'late'",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, 'bot', 'helper')")
        .bind(Uuid::now_v7())
        .execute(&pool)
        .await
        .unwrap();

    verify_account_by_operator(&pool, "jane").await.unwrap();

    assert!(matches!(
        verify_account_by_operator(&pool, "john").await,
        Err(VerifyAccountError::EmailAddressTaken)
    ));
    assert!(matches!(
        verify_account_by_operator(&pool, "late").await,
        Err(VerifyAccountError::RegistrationExpired)
    ));
    for unknown in ["nobody", "helper", "not a name"] {
        assert!(matches!(
            verify_account_by_operator(&pool, unknown).await,
            Err(VerifyAccountError::UnknownAccount)
        ));
    }
    assert_eq!(app.audit_entries("account.verified").await.len(), 1);
    assert_eq!(
        app.log_in("john", &PASSWORD).await.body["error"]["code"],
        "email_not_verified"
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn issues_a_single_use_reset_link_and_signs_out_every_session(pool: PgPool) {
    let app = TestApp::new(&pool);
    app.register("jane", "jane@example.com").await;
    verify_account_by_operator(&pool, "jane").await.unwrap();
    let session = app.log_in("jane", &PASSWORD).await.cookie.unwrap();
    app.log_in("jane", &PASSWORD).await;

    let earlier = issue_password_reset_by_operator(&pool, "jane", APP_URL)
        .await
        .unwrap();
    let issued = issue_password_reset_by_operator(&pool, "jane", APP_URL)
        .await
        .unwrap();

    assert!(!format!("{issued:?}").contains(token_of(issued.link())));
    let stored: Vec<Vec<u8>> = sqlx::query_scalar("SELECT token_hash FROM password_reset_tokens")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(
        stored,
        vec![Sha256::digest(token_of(issued.link()).as_bytes()).to_vec()]
    );
    let superseded = app
        .send(
            Method::POST,
            "/api/v1/auth/password-reset/confirm",
            None,
            &json!({ "token": token_of(earlier.link()), "new_password": *NEW_PASSWORD }),
        )
        .await;
    assert_eq!(superseded.body["error"]["code"], "invalid_token");
    assert_eq!(app.count("SELECT count(*) FROM sessions").await, 0);
    let account = app
        .send(Method::GET, "/api/v1/account", Some(&session), &Value::Null)
        .await;
    assert_eq!(account.status, StatusCode::UNAUTHORIZED);
    let reset = json!({ "token": token_of(issued.link()), "new_password": *NEW_PASSWORD });
    let confirmed = app
        .send(
            Method::POST,
            "/api/v1/auth/password-reset/confirm",
            None,
            &reset,
        )
        .await;
    assert_eq!(confirmed.status, StatusCode::OK, "{}", confirmed.body);
    let reused = app
        .send(
            Method::POST,
            "/api/v1/auth/password-reset/confirm",
            None,
            &reset,
        )
        .await;
    assert_eq!(reused.body["error"]["code"], "invalid_token");
    assert_eq!(
        app.log_in("jane", &PASSWORD).await.body["error"]["code"],
        "invalid_credentials"
    );
    assert_eq!(
        app.log_in("jane", &NEW_PASSWORD).await.status,
        StatusCode::OK
    );
    assert_eq!(
        app.count("SELECT count(*) FROM password_reset_deliveries")
            .await,
        0
    );
    let entry = (
        None,
        app.identity_id("jane").await,
        json!({ "source": "command_line" }),
    );
    assert_eq!(
        app.audit_entries("account.password_reset_issued").await,
        vec![entry.clone(), entry]
    );
    let stored: Vec<Vec<u8>> = sqlx::query_scalar("SELECT token_hash FROM password_reset_tokens")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert!(stored.is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn refuses_reset_links_for_unknown_unverified_and_passwordless_accounts(pool: PgPool) {
    let app = TestApp::new(&pool);
    app.register("jane", "jane@example.com").await;
    app.register("john", "john@example.com").await;
    verify_account_by_operator(&pool, "john").await.unwrap();
    sqlx::query(
        "DELETE FROM password_credentials USING identities
         WHERE identities.id = password_credentials.user_id AND identities.username = 'john'",
    )
    .execute(&pool)
    .await
    .unwrap();

    assert!(matches!(
        issue_password_reset_by_operator(&pool, "jane", APP_URL).await,
        Err(OperatorPasswordResetError::AccountNotVerified)
    ));
    assert!(matches!(
        issue_password_reset_by_operator(&pool, "john", APP_URL).await,
        Err(OperatorPasswordResetError::NoPassword)
    ));
    for unknown in ["nobody", "not a name"] {
        assert!(matches!(
            issue_password_reset_by_operator(&pool, unknown, APP_URL).await,
            Err(OperatorPasswordResetError::UnknownAccount)
        ));
    }
    assert_eq!(
        app.count("SELECT count(*) FROM password_reset_tokens")
            .await,
        0
    );
    assert!(
        app.audit_entries("account.password_reset_issued")
            .await
            .is_empty()
    );
}
