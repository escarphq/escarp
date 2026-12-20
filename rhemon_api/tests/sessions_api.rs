// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{net::SocketAddr, time::Duration};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{
        HeaderMap, Method, Request, StatusCode,
        header::{CACHE_CONTROL, CONTENT_TYPE, COOKIE, RETRY_AFTER, SET_COOKIE, USER_AGENT},
    },
};
use http_body_util::BodyExt;
use rhemon_api::{
    accounts::{
        EmailVerificationLimits, RecipientHashKey, clean_up_expired_sessions,
        confirm_email_verification, issue_email_verification,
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
const PASSWORD: &str = "correct horse battery staple";
const UNLIMITED_REQUESTS: u32 = 1_000;
const CSRF_HEADER: &str = "x-csrf-token";

#[derive(Clone)]
struct TestApp {
    router: Router,
    pool: PgPool,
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

    fn set_cookie(&self) -> Option<&str> {
        self.headers
            .get(SET_COOKIE)
            .map(|value| value.to_str().unwrap())
    }
}

struct Session {
    cookie: String,
    csrf_token: String,
    id: String,
}

impl Session {
    fn token(&self) -> &str {
        self.cookie.split_once('=').unwrap().1
    }
}

fn unlimited_sessions() -> SessionConfig {
    SessionConfig {
        login_rate_limit_requests: UNLIMITED_REQUESTS,
        login_identifier_limit: UNLIMITED_REQUESTS,
        ..SessionConfig::default()
    }
}

impl TestApp {
    fn new(pool: PgPool, sessions: SessionConfig) -> Self {
        let registration = RegistrationConfig {
            rate_limit_requests: UNLIMITED_REQUESTS,
            ..RegistrationConfig::default()
        };
        let router = build_router(AppState::new(
            pool.clone(),
            &registration,
            &EmailVerificationConfig::default(),
            &sessions,
            &ArticleConfig::default(),
            TrustedProxies::default(),
            None,
        ));
        Self { router, pool }
    }

    fn with_defaults(pool: PgPool) -> Self {
        Self::new(pool, unlimited_sessions())
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        session: Option<(&str, Option<&str>)>,
        body: Option<&Value>,
        client: &str,
    ) -> ApiResponse {
        let mut builder = Request::builder()
            .method(method)
            .uri(path)
            .header(USER_AGENT, "RhemonTest/1.0");
        if let Some((cookie, csrf_token)) = session {
            builder = builder.header(COOKIE, cookie);
            if let Some(csrf_token) = csrf_token {
                builder = builder.header(CSRF_HEADER, csrf_token);
            }
        }
        let mut request = match body {
            Some(body) => builder
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
            None => builder.body(Body::empty()).unwrap(),
        };
        let peer = SocketAddr::new(client.parse().unwrap(), 50_000);
        request.extensions_mut().insert(ConnectInfo(peer));

        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        };
        ApiResponse {
            status,
            headers,
            body,
        }
    }

    async fn attempt_login(&self, client: &str, identifier: &str, password: &str) -> ApiResponse {
        let body = json!({ "identifier": identifier, "password": password });
        self.send(
            Method::POST,
            "/api/v1/auth/login",
            None,
            Some(&body),
            client,
        )
        .await
    }

    async fn log_in(&self, identifier: &str) -> Session {
        let response = self.attempt_login(CLIENT, identifier, PASSWORD).await;
        assert_eq!(response.status, StatusCode::OK, "{}", response.body);
        let cookie = response
            .set_cookie()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();
        Session {
            cookie,
            csrf_token: response.body["csrf_token"].as_str().unwrap().to_owned(),
            id: response.body["session"]["id"].as_str().unwrap().to_owned(),
        }
    }

    async fn get(&self, path: &str, session: &Session) -> ApiResponse {
        self.send(
            Method::GET,
            path,
            Some((&session.cookie, None)),
            None,
            CLIENT,
        )
        .await
    }

    async fn protected(
        &self,
        method: Method,
        path: &str,
        session: &Session,
        csrf_token: Option<&str>,
    ) -> ApiResponse {
        self.send(
            method,
            path,
            Some((&session.cookie, csrf_token)),
            None,
            CLIENT,
        )
        .await
    }

    async fn register(&self, username: &str, email: &str) -> Uuid {
        let body = json!({ "username": username, "email": email, "password": PASSWORD });
        let response = self
            .send(
                Method::POST,
                "/api/v1/auth/register",
                None,
                Some(&body),
                CLIENT,
            )
            .await;
        assert_eq!(response.status, StatusCode::ACCEPTED);
        sqlx::query_scalar(
            "SELECT users.id FROM users
             JOIN identities ON identities.id = users.id
             WHERE identities.username = $1",
        )
        .bind(username)
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }

    async fn register_verified(&self, username: &str, email: &str) -> Uuid {
        let id = self.register(username, email).await;
        let limits = EmailVerificationLimits {
            per_recipient: UNLIMITED_REQUESTS,
            per_account: UNLIMITED_REQUESTS,
            window: Duration::from_secs(3600),
        };
        let key = RecipientHashKey::from_hex(&"5e".repeat(32)).unwrap();
        let identity_id = sqlx::query_scalar("SELECT id FROM users WHERE id = $1")
            .bind(id)
            .fetch_one(&self.pool)
            .await
            .unwrap();
        let issued = issue_email_verification(
            &self.pool,
            identity_id,
            &limits,
            &key,
            Duration::from_secs(3600),
        )
        .await
        .unwrap();
        confirm_email_verification(&self.pool, issued.token.as_str())
            .await
            .unwrap();
        id
    }

    async fn session_count(&self, user_id: Uuid) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM sessions WHERE user_id = $1")
            .bind(user_id)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn execute(&self, statement: &'static str, session: &Session) {
        sqlx::query(statement)
            .bind(Uuid::parse_str(&session.id).unwrap())
            .execute(&self.pool)
            .await
            .unwrap();
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn logs_in_with_username_or_verified_email(pool: PgPool) {
    let app = TestApp::with_defaults(pool);
    app.register_verified("jane", "Jane@Example.com").await;

    let by_username = app.attempt_login(CLIENT, "Jane", PASSWORD).await;
    let by_email = app
        .attempt_login(CLIENT, "jane@example.com", PASSWORD)
        .await;

    for response in [&by_username, &by_email] {
        assert_eq!(response.status, StatusCode::OK);
        assert_eq!(response.headers[CACHE_CONTROL], "no-store");
        assert_eq!(response.body["account"]["username"], "jane");
        assert_eq!(response.body["account"]["email"], "Jane@Example.com");
        assert_eq!(response.body["session"]["current"], true);
        assert_eq!(response.body["session"]["user_agent"], "RhemonTest/1.0");
        assert_eq!(response.body["csrf_token"].as_str().unwrap().len(), 64);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_accounts_whose_username_became_reserved(pool: PgPool) {
    let app = TestApp::with_defaults(pool.clone());
    let id = app.register_verified("keeper", "keeper@example.com").await;
    sqlx::query("UPDATE identities SET username = 'rhemon' WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();

    let session = app.log_in("Rhemon").await;
    let profile = app.get("/api/v1/users/rhemon", &session).await;

    assert_eq!(profile.status, StatusCode::OK);
    assert_eq!(profile.body["user"]["username"], "rhemon");
}

#[sqlx::test(migrations = "../migrations")]
async fn issues_secure_http_only_cookies(pool: PgPool) {
    let app = TestApp::with_defaults(pool);
    app.register_verified("jane", "jane@example.com").await;

    let response = app.attempt_login(CLIENT, "jane", PASSWORD).await;
    let cookie = response.set_cookie().unwrap();

    assert!(cookie.starts_with("__Host-rhemon_session="));
    assert!(cookie.contains("; Path=/;"));
    assert!(cookie.contains("; HttpOnly"));
    assert!(cookie.contains("; SameSite=Lax"));
    assert!(cookie.contains("; Secure"));
    assert!(cookie.contains(&format!(
        "; Max-Age={};",
        SessionConfig::default().lifetime.as_secs()
    )));
    assert!(!cookie.contains("Domain"));
}

#[sqlx::test(migrations = "../migrations")]
async fn stores_only_token_hashes(pool: PgPool) {
    let app = TestApp::with_defaults(pool.clone());
    app.register_verified("jane", "jane@example.com").await;

    let session = app.log_in("jane").await;
    let stored: Vec<u8> = sqlx::query_scalar("SELECT token_hash FROM sessions")
        .fetch_one(&pool)
        .await
        .unwrap();
    let row_text: String = sqlx::query_scalar("SELECT sessions::text FROM sessions")
        .fetch_one(&pool)
        .await
        .unwrap();

    assert_eq!(stored, Sha256::digest(session.token()).to_vec());
    assert!(!row_text.contains(session.token()));
    assert!(!row_text.contains(&session.csrf_token));
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_credentials_uniformly(pool: PgPool) {
    let app = TestApp::with_defaults(pool.clone());
    app.register_verified("jane", "jane@example.com").await;

    let attempts = [
        ("jane", "correct horse battery stapler"),
        ("jane@example.com", "wrong password entirely"),
        ("john", PASSWORD),
        ("john@example.com", PASSWORD),
        ("rhemon", PASSWORD),
        ("not a valid identifier", PASSWORD),
        ("jane", ""),
    ];
    let mut responses = Vec::new();
    for (identifier, password) in attempts {
        responses.push(app.attempt_login(CLIENT, identifier, password).await);
    }

    for response in &responses {
        assert_eq!(response.status, StatusCode::UNAUTHORIZED);
        assert_eq!(response.error_code(), "invalid_credentials");
        assert_eq!(response.body, responses[0].body);
        assert!(response.set_cookie().is_none());
    }
    let sessions: i64 = sqlx::query_scalar("SELECT count(*) FROM sessions")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(sessions, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_malformed_login_requests(pool: PgPool) {
    let app = TestApp::with_defaults(pool);

    let response = app
        .send(
            Method::POST,
            "/api/v1/auth/login",
            None,
            Some(&json!({ "identifier": "jane" })),
            CLIENT,
        )
        .await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
    assert_eq!(response.error_code(), "invalid_request_body");
}

async fn attempt_login_with_headers(app: &TestApp, headers: &[(&str, &str)]) -> (StatusCode, bool) {
    let body = json!({ "identifier": "jane", "password": PASSWORD }).to_string();
    let mut builder = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/auth/login")
        .header(CONTENT_TYPE, "application/json");
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    let mut request = builder.body(Body::from(body)).unwrap();
    let peer = SocketAddr::new(CLIENT.parse().unwrap(), 50_000);
    request.extensions_mut().insert(ConnectInfo(peer));

    let response = app.router.clone().oneshot(request).await.unwrap();
    (
        response.status(),
        response.headers().contains_key(SET_COOKIE),
    )
}

#[sqlx::test(migrations = "../migrations")]
async fn accepts_logins_from_the_app_origin_and_non_browser_clients(pool: PgPool) {
    let app = TestApp::with_defaults(pool);
    app.register_verified("jane", "jane@example.com").await;

    for headers in [
        &[
            ("origin", "http://localhost:3000"),
            ("sec-fetch-site", "same-origin"),
        ][..],
        &[("origin", "http://LOCALHOST:3000")],
        &[("sec-fetch-site", "none")],
        &[],
    ] {
        let (status, cookie_set) = attempt_login_with_headers(&app, headers).await;

        assert_eq!(status, StatusCode::OK, "{headers:?}");
        assert!(cookie_set);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_logins_from_foreign_origins(pool: PgPool) {
    let app = TestApp::with_defaults(pool);
    let id = app.register_verified("jane", "jane@example.com").await;

    for headers in [
        &[
            ("origin", "https://evil.example"),
            ("sec-fetch-site", "cross-site"),
        ][..],
        &[("origin", "http://localhost:3001")],
        &[("origin", "https://localhost:3000")],
        &[("origin", "null")],
        &[("sec-fetch-site", "cross-site")],
        &[("sec-fetch-site", "same-site")],
    ] {
        let (status, cookie_set) = attempt_login_with_headers(&app, headers).await;

        assert_eq!(status, StatusCode::FORBIDDEN, "{headers:?}");
        assert!(!cookie_set);
    }
    assert_eq!(app.session_count(id).await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn checks_the_origin_against_the_public_app_url(pool: PgPool) {
    let registration = RegistrationConfig {
        rate_limit_requests: UNLIMITED_REQUESTS,
        ..RegistrationConfig::default()
    };
    let router = build_router(AppState::new(
        pool.clone(),
        &registration,
        &EmailVerificationConfig {
            public_app_url: "https://rhemon.example/wiki".to_owned(),
            ..EmailVerificationConfig::default()
        },
        &unlimited_sessions(),
        &ArticleConfig::default(),
        TrustedProxies::default(),
        None,
    ));
    let app = TestApp { router, pool };
    app.register_verified("jane", "jane@example.com").await;

    let (same_origin, _) =
        attempt_login_with_headers(&app, &[("origin", "https://rhemon.example")]).await;
    let (forwarded, _) = attempt_login_with_headers(
        &app,
        &[
            ("origin", "https://evil.example"),
            ("host", "evil.example"),
            ("x-forwarded-host", "evil.example"),
            ("x-forwarded-proto", "https"),
        ],
    )
    .await;

    assert_eq!(same_origin, StatusCode::OK);
    assert_eq!(forwarded, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_json_login_requests(pool: PgPool) {
    let app = TestApp::with_defaults(pool);
    let id = app.register_verified("jane", "jane@example.com").await;
    let body = json!({ "identifier": "jane", "password": PASSWORD }).to_string();

    for content_type in [
        Some("text/plain"),
        Some("application/x-www-form-urlencoded"),
        None,
    ] {
        let mut builder = Request::builder()
            .method(Method::POST)
            .uri("/api/v1/auth/login");
        if let Some(content_type) = content_type {
            builder = builder.header(CONTENT_TYPE, content_type);
        }
        let mut request = builder.body(Body::from(body.clone())).unwrap();
        let peer = SocketAddr::new(CLIENT.parse().unwrap(), 50_000);
        request.extensions_mut().insert(ConnectInfo(peer));

        let response = app.router.clone().oneshot(request).await.unwrap();

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert!(response.headers().get(SET_COOKIE).is_none());
    }
    assert_eq!(app.session_count(id).await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn only_verified_accounts_can_log_in(pool: PgPool) {
    let app = TestApp::with_defaults(pool);
    let id = app.register("jane", "jane@example.com").await;

    let correct = app.attempt_login(CLIENT, "jane", PASSWORD).await;
    let wrong = app
        .attempt_login(CLIENT, "jane", "correct horse battery stapler")
        .await;
    let by_email = app
        .attempt_login(CLIENT, "jane@example.com", PASSWORD)
        .await;

    assert_eq!(correct.status, StatusCode::FORBIDDEN);
    assert_eq!(correct.error_code(), "email_not_verified");
    assert!(correct.set_cookie().is_none());
    assert_eq!(wrong.error_code(), "invalid_credentials");
    assert_eq!(by_email.error_code(), "invalid_credentials");
    assert_eq!(app.session_count(id).await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn ignores_unverified_addresses_of_other_accounts(pool: PgPool) {
    let app = TestApp::with_defaults(pool);
    let verified = app.register_verified("jane", "shared@example.com").await;
    let unverified = app.register("john", "shared@example.com").await;

    let response = app
        .attempt_login(CLIENT, "shared@example.com", PASSWORD)
        .await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body["account"]["username"], "jane");
    assert_eq!(app.session_count(verified).await, 1);
    assert_eq!(app.session_count(unverified).await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn returns_the_authenticated_account(pool: PgPool) {
    let app = TestApp::with_defaults(pool);
    let id = app.register_verified("jane", "jane@example.com").await;
    let session = app.log_in("jane").await;

    let response = app.get("/api/v1/account", &session).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.headers[CACHE_CONTROL], "no-store");
    let registered_at = response.body["account"]["registered_at"].as_str().unwrap();
    assert!(registered_at.ends_with('Z'), "{registered_at}");
    assert_eq!(
        response.body,
        json!({ "account": {
            "id": id.to_string(),
            "username": "jane",
            "display_name": "jane",
            "default_avatar_color": id.as_bytes()[15] % 8,
            "email": "jane@example.com",
            "email_verified": true,
            "registered_at": registered_at,
        }})
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_a_valid_session(pool: PgPool) {
    let app = TestApp::with_defaults(pool);
    let forged = format!("__Host-rhemon_session={}", "ab".repeat(32));

    for cookie in [None, Some("__Host-rhemon_session=garbage"), Some(&*forged)] {
        let session = cookie.map(|cookie| (cookie, None));
        let response = app
            .send(Method::GET, "/api/v1/account", session, None, CLIENT)
            .await;

        assert_eq!(response.status, StatusCode::UNAUTHORIZED);
        assert_eq!(response.error_code(), "unauthenticated");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn returns_the_current_session_with_its_csrf_token(pool: PgPool) {
    let app = TestApp::with_defaults(pool);
    app.register_verified("jane", "jane@example.com").await;
    let session = app.log_in("jane").await;

    let response = app.get("/api/v1/auth/session", &session).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.headers[CACHE_CONTROL], "no-store");
    assert_eq!(response.body["session"]["id"], session.id);
    assert_eq!(response.body["session"]["current"], true);
    assert_eq!(response.body["csrf_token"], session.csrf_token);
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_the_session_csrf_token_for_logouts(pool: PgPool) {
    let app = TestApp::with_defaults(pool);
    app.register_verified("jane", "jane@example.com").await;
    app.register_verified("john", "john@example.com").await;
    let session = app.log_in("jane").await;
    let other = app.log_in("john").await;

    for (method, path) in [
        (Method::POST, "/api/v1/auth/logout"),
        (Method::DELETE, "/api/v1/auth/sessions"),
    ] {
        for csrf_token in [None, Some("0".repeat(64)), Some(other.csrf_token.clone())] {
            let response = app
                .protected(method.clone(), path, &session, csrf_token.as_deref())
                .await;

            assert_eq!(response.status, StatusCode::FORBIDDEN, "{method} {path}");
            assert_eq!(response.error_code(), "csrf_token_invalid");
        }
    }
    assert_eq!(
        app.get("/api/v1/account", &session).await.status,
        StatusCode::OK
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn logs_out_the_current_session(pool: PgPool) {
    let app = TestApp::with_defaults(pool);
    let id = app.register_verified("jane", "jane@example.com").await;
    let session = app.log_in("jane").await;
    let other = app.log_in("jane").await;

    let response = app
        .protected(
            Method::POST,
            "/api/v1/auth/logout",
            &session,
            Some(&session.csrf_token),
        )
        .await;

    assert_eq!(response.status, StatusCode::NO_CONTENT);
    assert!(response.set_cookie().unwrap().contains("Max-Age=0"));
    assert_eq!(
        app.get("/api/v1/account", &session).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.get("/api/v1/account", &other).await.status,
        StatusCode::OK
    );
    assert_eq!(app.session_count(id).await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn logs_out_all_sessions_of_the_account(pool: PgPool) {
    let app = TestApp::with_defaults(pool);
    let jane = app.register_verified("jane", "jane@example.com").await;
    let john = app.register_verified("john", "john@example.com").await;
    let first = app.log_in("jane").await;
    let second = app.log_in("jane@example.com").await;
    let unrelated = app.log_in("john").await;

    let response = app
        .protected(
            Method::DELETE,
            "/api/v1/auth/sessions",
            &first,
            Some(&first.csrf_token),
        )
        .await;

    assert_eq!(response.status, StatusCode::NO_CONTENT);
    assert!(response.set_cookie().unwrap().contains("Max-Age=0"));
    for session in [&first, &second] {
        assert_eq!(
            app.get("/api/v1/account", session).await.status,
            StatusCode::UNAUTHORIZED
        );
    }
    assert_eq!(
        app.get("/api/v1/account", &unrelated).await.status,
        StatusCode::OK
    );
    assert_eq!(app.session_count(jane).await, 0);
    assert_eq!(app.session_count(john).await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_the_sessions_of_the_account(pool: PgPool) {
    let app = TestApp::with_defaults(pool);
    app.register_verified("jane", "jane@example.com").await;
    app.register_verified("john", "john@example.com").await;
    let first = app.log_in("jane").await;
    let second = app.log_in("jane").await;
    app.log_in("john").await;

    let response = app.get("/api/v1/auth/sessions", &first).await;

    assert_eq!(response.status, StatusCode::OK);
    let sessions = response.body["sessions"].as_array().unwrap();
    assert_eq!(sessions.len(), 2);
    let current: Vec<_> = sessions
        .iter()
        .filter(|session| session["current"] == true)
        .collect();
    assert_eq!(current.len(), 1);
    assert_eq!(current[0]["id"], first.id);
    assert!(sessions.iter().any(|session| session["id"] == second.id));
    for session in sessions {
        for field in ["created_at", "last_seen_at", "expires_at"] {
            assert!(session[field].as_str().unwrap().ends_with('Z'));
        }
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn revokes_individual_sessions_of_the_account_only(pool: PgPool) {
    let app = TestApp::with_defaults(pool);
    app.register_verified("jane", "jane@example.com").await;
    app.register_verified("john", "john@example.com").await;
    let current = app.log_in("jane").await;
    let other = app.log_in("jane").await;
    let foreign = app.log_in("john").await;
    let revoke = |id: String| format!("/api/v1/auth/sessions/{id}");

    let foreign_response = app
        .protected(
            Method::DELETE,
            &revoke(foreign.id.clone()),
            &current,
            Some(&current.csrf_token),
        )
        .await;
    let malformed_response = app
        .protected(
            Method::DELETE,
            &revoke("not-a-session".to_owned()),
            &current,
            Some(&current.csrf_token),
        )
        .await;
    let without_csrf = app
        .protected(Method::DELETE, &revoke(other.id.clone()), &current, None)
        .await;
    let revoked = app
        .protected(
            Method::DELETE,
            &revoke(other.id.clone()),
            &current,
            Some(&current.csrf_token),
        )
        .await;

    assert_eq!(foreign_response.status, StatusCode::NOT_FOUND);
    assert_eq!(malformed_response.status, StatusCode::NOT_FOUND);
    assert_eq!(without_csrf.status, StatusCode::FORBIDDEN);
    assert_eq!(revoked.status, StatusCode::NO_CONTENT);
    assert!(revoked.set_cookie().is_none());
    assert_eq!(
        app.get("/api/v1/account", &other).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.get("/api/v1/account", &foreign).await.status,
        StatusCode::OK
    );
    assert_eq!(
        app.get("/api/v1/account", &current).await.status,
        StatusCode::OK
    );

    let own = app
        .protected(
            Method::DELETE,
            &revoke(current.id.clone()),
            &current,
            Some(&current.csrf_token),
        )
        .await;
    assert_eq!(own.status, StatusCode::NO_CONTENT);
    assert!(own.set_cookie().unwrap().contains("Max-Age=0"));
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_expired_sessions(pool: PgPool) {
    let app = TestApp::with_defaults(pool);
    app.register_verified("jane", "jane@example.com").await;
    let session = app.log_in("jane").await;

    app.execute(
        "UPDATE sessions SET expires_at = now() - interval '1 second' WHERE id = $1",
        &session,
    )
    .await;

    let response = app.get("/api/v1/account", &session).await;
    assert_eq!(response.status, StatusCode::UNAUTHORIZED);
    assert_eq!(response.error_code(), "unauthenticated");
}

#[sqlx::test(migrations = "../migrations")]
async fn extends_idle_sessions_up_to_the_absolute_lifetime(pool: PgPool) {
    let app = TestApp::with_defaults(pool.clone());
    app.register_verified("jane", "jane@example.com").await;
    let session = app.log_in("jane").await;
    let expiry_gap = || async {
        sqlx::query_scalar::<_, f64>(
            "SELECT extract(epoch FROM absolute_expires_at - expires_at)::float8 FROM sessions",
        )
        .fetch_one(&pool)
        .await
        .unwrap()
    };

    app.execute(
        "UPDATE sessions
         SET last_seen_at = now() - interval '2 minutes',
             expires_at = now() + interval '1 minute'
         WHERE id = $1",
        &session,
    )
    .await;
    assert_eq!(
        app.get("/api/v1/account", &session).await.status,
        StatusCode::OK
    );
    let idle = SessionConfig::default().idle_timeout.as_secs_f64();
    let lifetime = SessionConfig::default().lifetime.as_secs_f64();
    let gap = expiry_gap().await;
    assert!((gap - (lifetime - idle)).abs() < 5.0, "{gap}");

    app.execute(
        "UPDATE sessions
         SET last_seen_at = now() - interval '2 minutes',
             absolute_expires_at = now() + interval '1 hour',
             expires_at = now() + interval '1 minute'
         WHERE id = $1",
        &session,
    )
    .await;
    assert_eq!(
        app.get("/api/v1/account", &session).await.status,
        StatusCode::OK
    );
    assert_eq!(expiry_gap().await, 0.0);

    app.execute(
        "UPDATE sessions
         SET absolute_expires_at = now() - interval '1 second',
             expires_at = now() - interval '1 second'
         WHERE id = $1",
        &session,
    )
    .await;
    assert_eq!(
        app.get("/api/v1/account", &session).await.status,
        StatusCode::UNAUTHORIZED
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn replaces_the_presented_session_on_login(pool: PgPool) {
    let app = TestApp::with_defaults(pool);
    let id = app.register_verified("jane", "jane@example.com").await;
    let previous = app.log_in("jane").await;

    let body = json!({ "identifier": "jane", "password": PASSWORD });
    let response = app
        .send(
            Method::POST,
            "/api/v1/auth/login",
            Some((&previous.cookie, None)),
            Some(&body),
            CLIENT,
        )
        .await;

    assert_eq!(response.status, StatusCode::OK);
    assert_ne!(response.body["session"]["id"], previous.id);
    assert_eq!(
        app.get("/api/v1/account", &previous).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(app.session_count(id).await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_sessions_per_account_under_concurrent_logins(pool: PgPool) {
    let app = TestApp::new(
        pool,
        SessionConfig {
            max_per_user: 3,
            ..unlimited_sessions()
        },
    );
    let id = app.register_verified("jane", "jane@example.com").await;

    let mut logins = tokio::task::JoinSet::new();
    for _ in 0..8 {
        let app = app.clone();
        logins.spawn(async move { app.attempt_login(CLIENT, "jane", PASSWORD).await });
    }
    let responses = logins.join_all().await;

    assert!(
        responses
            .iter()
            .all(|response| response.status == StatusCode::OK)
    );
    assert_eq!(app.session_count(id).await, 3);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_the_new_session_when_evicting(pool: PgPool) {
    let app = TestApp::new(
        pool,
        SessionConfig {
            max_per_user: 1,
            ..unlimited_sessions()
        },
    );
    let id = app.register_verified("jane", "jane@example.com").await;
    let earlier = app.log_in("jane").await;
    app.execute(
        "UPDATE sessions SET last_seen_at = now() + interval '1 hour' WHERE id = $1",
        &earlier,
    )
    .await;

    let session = app.log_in("jane").await;

    assert_eq!(
        app.get("/api/v1/account", &session).await.status,
        StatusCode::OK
    );
    assert_eq!(
        app.get("/api/v1/account", &earlier).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(app.session_count(id).await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn handles_concurrent_revocations(pool: PgPool) {
    let app = TestApp::with_defaults(pool);
    let id = app.register_verified("jane", "jane@example.com").await;
    let session = app.log_in("jane").await;

    let (logout, everywhere, account) = tokio::join!(
        app.protected(
            Method::POST,
            "/api/v1/auth/logout",
            &session,
            Some(&session.csrf_token)
        ),
        app.protected(
            Method::DELETE,
            "/api/v1/auth/sessions",
            &session,
            Some(&session.csrf_token)
        ),
        app.get("/api/v1/account", &session),
    );

    for response in [&logout, &everywhere] {
        assert!(
            [StatusCode::NO_CONTENT, StatusCode::UNAUTHORIZED].contains(&response.status),
            "{}",
            response.status
        );
    }
    assert!([StatusCode::OK, StatusCode::UNAUTHORIZED].contains(&account.status));
    assert_eq!(app.session_count(id).await, 0);
    assert_eq!(
        app.get("/api/v1/account", &session).await.status,
        StatusCode::UNAUTHORIZED
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn rate_limits_login_attempts_per_client(pool: PgPool) {
    let app = TestApp::new(
        pool,
        SessionConfig {
            login_rate_limit_requests: 2,
            ..unlimited_sessions()
        },
    );

    for _ in 0..2 {
        let response = app.attempt_login(CLIENT, "jane", PASSWORD).await;
        assert_eq!(response.status, StatusCode::UNAUTHORIZED);
    }
    let limited = app.attempt_login(CLIENT, "jane", PASSWORD).await;
    let other_client = app.attempt_login("203.0.113.9", "jane", PASSWORD).await;

    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(limited.headers.contains_key(RETRY_AFTER));
    assert_eq!(other_client.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "../migrations")]
async fn rate_limits_attempts_per_identifier_across_clients(pool: PgPool) {
    let app = TestApp::new(
        pool,
        SessionConfig {
            login_identifier_limit: 2,
            ..unlimited_sessions()
        },
    );
    app.register_verified("jane", "jane@example.com").await;
    let clients = ["198.51.100.1", "198.51.100.2", "198.51.100.3"];

    let mut existing = Vec::new();
    let mut unknown = Vec::new();
    for client in clients {
        existing.push(
            app.attempt_login(client, "Jane", "wrong password guess")
                .await,
        );
        unknown.push(
            app.attempt_login(client, "nobody", "wrong password guess")
                .await,
        );
    }
    let other_identifier = app
        .attempt_login(CLIENT, "jane@example.com", PASSWORD)
        .await;

    for responses in [&existing, &unknown] {
        assert_eq!(responses[0].status, StatusCode::UNAUTHORIZED);
        assert_eq!(responses[1].status, StatusCode::UNAUTHORIZED);
        assert_eq!(responses[2].status, StatusCode::TOO_MANY_REQUESTS);
    }
    assert_eq!(other_identifier.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn cleans_up_expired_sessions(pool: PgPool) {
    let app = TestApp::with_defaults(pool.clone());
    let id = app.register_verified("jane", "jane@example.com").await;
    let expired = app.log_in("jane").await;
    let active = app.log_in("jane").await;
    app.execute(
        "UPDATE sessions SET expires_at = now() - interval '1 second' WHERE id = $1",
        &expired,
    )
    .await;

    let deleted = clean_up_expired_sessions(&pool).await.unwrap();

    assert_eq!(deleted, 1);
    assert_eq!(app.session_count(id).await, 1);
    assert_eq!(
        app.get("/api/v1/account", &active).await.status,
        StatusCode::OK
    );
    assert_eq!(clean_up_expired_sessions(&pool).await.unwrap(), 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn deleting_an_account_removes_its_sessions(pool: PgPool) {
    let app = TestApp::with_defaults(pool.clone());
    let id = app.register_verified("jane", "jane@example.com").await;
    let session = app.log_in("jane").await;

    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(app.session_count(id).await, 0);
    assert_eq!(
        app.get("/api/v1/account", &session).await.status,
        StatusCode::UNAUTHORIZED
    );
}
