// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{net::SocketAddr, time::Duration};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{
        HeaderMap, Method, Request, StatusCode,
        header::{
            CACHE_CONTROL, CONTENT_TYPE, COOKIE, ETAG, IF_NONE_MATCH, RETRY_AFTER, SET_COOKIE,
            USER_AGENT,
        },
    },
};
use futures_util::future::join_all;
use http_body_util::BodyExt;
use rhemon_api::{
    accounts::{
        AwardBadgeError, Badge, BadgeAward, BadgeOrigin, BadgeRevocation, EmailVerificationLimits,
        IdentityId, IdentityKind, RecipientHashKey, RevokeBadgeError, award_badge,
        confirm_email_verification, issue_email_verification, list_held_badges, revoke_badge,
    },
    app::build_router,
    client_ip::TrustedProxies,
    config::{ArticleConfig, EmailVerificationConfig, RegistrationConfig, SessionConfig},
    state::AppState,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const CLIENT: &str = "198.51.100.7";
const PASSWORD: &str = "correct horse battery staple";
const NEW_PASSWORD: &str = "a completely different passphrase";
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
}

struct Session {
    cookie: String,
    csrf_token: String,
}

impl TestApp {
    fn new(pool: PgPool) -> Self {
        let registration = RegistrationConfig {
            rate_limit_requests: UNLIMITED_REQUESTS,
            ..RegistrationConfig::default()
        };
        let sessions = SessionConfig {
            login_rate_limit_requests: UNLIMITED_REQUESTS,
            login_identifier_limit: UNLIMITED_REQUESTS,
            ..SessionConfig::default()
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

    async fn send(
        &self,
        method: Method,
        path: &str,
        session: Option<(&str, Option<&str>)>,
        body: Option<&Value>,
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
        let peer = SocketAddr::new(CLIENT.parse().unwrap(), 50_000);
        request.extensions_mut().insert(ConnectInfo(peer));
        self.dispatch(request).await
    }

    async fn dispatch(&self, request: Request<Body>) -> ApiResponse {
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

    async fn attempt_login(&self, identifier: &str, password: &str) -> ApiResponse {
        let body = json!({ "identifier": identifier, "password": password });
        self.send(Method::POST, "/api/v1/auth/login", None, Some(&body))
            .await
    }

    async fn log_in_with(&self, identifier: &str, password: &str) -> Session {
        let response = self.attempt_login(identifier, password).await;
        assert_eq!(response.status, StatusCode::OK, "{}", response.body);
        let cookie = response.headers[SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();
        Session {
            cookie,
            csrf_token: response.body["csrf_token"].as_str().unwrap().to_owned(),
        }
    }

    async fn log_in(&self, identifier: &str) -> Session {
        self.log_in_with(identifier, PASSWORD).await
    }

    async fn get(&self, path: &str, session: &Session) -> ApiResponse {
        self.send(Method::GET, path, Some((&session.cookie, None)), None)
            .await
    }

    async fn public_get(&self, path: &str) -> ApiResponse {
        self.send(Method::GET, path, None, None).await
    }

    async fn revalidate(&self, path: &str, entity_tag: &str) -> ApiResponse {
        let mut request = Request::builder()
            .uri(path)
            .header(IF_NONE_MATCH, entity_tag)
            .body(Body::empty())
            .unwrap();
        let peer = SocketAddr::new(CLIENT.parse().unwrap(), 50_000);
        request.extensions_mut().insert(ConnectInfo(peer));
        self.dispatch(request).await
    }

    async fn mutate(
        &self,
        method: Method,
        path: &str,
        session: &Session,
        body: Option<&Value>,
    ) -> ApiResponse {
        self.send(
            method,
            path,
            Some((&session.cookie, Some(&session.csrf_token))),
            body,
        )
        .await
    }

    async fn mutate_without_csrf(
        &self,
        method: Method,
        path: &str,
        session: &Session,
        body: Option<&Value>,
    ) -> ApiResponse {
        self.send(method, path, Some((&session.cookie, None)), body)
            .await
    }

    async fn register(&self, username: &str, email: &str) -> IdentityId {
        let body = json!({ "username": username, "email": email, "password": PASSWORD });
        let response = self
            .send(Method::POST, "/api/v1/auth/register", None, Some(&body))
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

    async fn register_verified(&self, username: &str, email: &str) -> IdentityId {
        let id = self.register(username, email).await;
        let limits = EmailVerificationLimits {
            per_recipient: UNLIMITED_REQUESTS,
            per_account: UNLIMITED_REQUESTS,
            window: Duration::from_secs(3600),
        };
        let key = RecipientHashKey::from_hex(&"5e".repeat(32)).unwrap();
        let issued =
            issue_email_verification(&self.pool, id, &limits, &key, Duration::from_secs(3600))
                .await
                .unwrap();
        confirm_email_verification(&self.pool, issued.token.as_str())
            .await
            .unwrap();
        id
    }

    async fn award(&self, identity: IdentityId, badge: Badge) -> Result<(), AwardBadgeError> {
        self.award_with(BadgeAward {
            identity,
            badge,
            origin: BadgeOrigin::System,
            valid_for: None,
            note: None,
        })
        .await
    }

    async fn award_with(&self, award: BadgeAward) -> Result<(), AwardBadgeError> {
        let mut connection = self.pool.acquire().await.unwrap();
        award_badge(&mut connection, award).await
    }

    async fn revoke(
        &self,
        identity: IdentityId,
        badge: Badge,
        revoked_by: IdentityId,
        note: &str,
    ) -> Result<(), RevokeBadgeError> {
        let mut connection = self.pool.acquire().await.unwrap();
        revoke_badge(
            &mut connection,
            BadgeRevocation {
                identity,
                badge,
                revoked_by,
                note: note.to_owned(),
            },
        )
        .await
    }

    async fn change_password(&self, session: &Session, current: &str, new: &str) -> ApiResponse {
        let body = json!({ "current_password": current, "new_password": new });
        self.mutate(
            Method::POST,
            "/api/v1/account/password",
            session,
            Some(&body),
        )
        .await
    }

    async fn feature(&self, session: &Session, badges: &[&str]) -> ApiResponse {
        let body = json!({ "badges": badges });
        self.mutate(
            Method::PUT,
            "/api/v1/account/badges/featured",
            session,
            Some(&body),
        )
        .await
    }
}

fn default_avatar_color(id: IdentityId) -> u8 {
    id.as_uuid().as_bytes()[15] % 8
}

fn profile_body(id: IdentityId, display_name: &str, biography: &str, version: i64) -> Value {
    json!({ "profile": {
        "username": "jane",
        "display_name": display_name,
        "biography": biography,
        "default_avatar_color": default_avatar_color(id),
        "avatar": null,
        "version": version,
    }})
}

fn badge_ids(response: &ApiResponse, list: &str) -> Vec<String> {
    let badges = match list {
        "own" => &response.body["badges"],
        _ => &response.body["user"]["badges"],
    };
    badges
        .as_array()
        .unwrap()
        .iter()
        .map(|badge| badge["id"].as_str().unwrap().to_owned())
        .collect()
}

#[sqlx::test(migrations = "../migrations")]
async fn reads_and_updates_the_own_profile(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.register_verified("jane", "jane@example.com").await;
    let session = app.log_in("jane").await;

    let initial = app.get("/api/v1/account/profile", &session).await;
    let updated = app
        .mutate(
            Method::PATCH,
            "/api/v1/account/profile",
            &session,
            Some(&json!({
                "version": 1,
                "display_name": "  Jane Doe ",
                "biography": "Maps.\r\nRivers.",
            })),
        )
        .await;
    let biography_only = app
        .mutate(
            Method::PATCH,
            "/api/v1/account/profile",
            &session,
            Some(&json!({ "version": 2, "biography": "" })),
        )
        .await;

    assert_eq!(initial.status, StatusCode::OK);
    assert_eq!(initial.headers[CACHE_CONTROL], "no-store");
    assert_eq!(initial.body, profile_body(jane, "jane", "", 1));
    assert_eq!(
        updated.body,
        profile_body(jane, "Jane Doe", "Maps.\nRivers.", 2)
    );
    assert_eq!(biography_only.body, profile_body(jane, "Jane Doe", "", 3));
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_profile_updates(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.register_verified("jane", "jane@example.com").await;
    let session = app.log_in("jane").await;

    let cases = [
        (json!({}), "invalid_request_body"),
        (json!({ "version": 1 }), "invalid_request_body"),
        (json!({ "display_name": "Jane" }), "invalid_request_body"),
        (
            json!({ "version": "1", "display_name": "Jane" }),
            "invalid_request_body",
        ),
        (
            json!({ "version": 0, "display_name": "Jane" }),
            "invalid_version",
        ),
        (
            json!({ "version": 1, "display_name": "Jane", "username": "janet" }),
            "invalid_request_body",
        ),
        (
            json!({ "version": 1, "avatar_media_id": "../secret" }),
            "invalid_request_body",
        ),
        (
            json!({ "version": 1, "display_name": 42 }),
            "invalid_request_body",
        ),
        (
            json!({ "version": 1, "display_name": "   " }),
            "invalid_display_name",
        ),
        (
            json!({ "version": 1, "display_name": "Jane\u{202E}" }),
            "invalid_display_name",
        ),
        (
            json!({ "version": 1, "biography": "a".repeat(501) }),
            "invalid_biography",
        ),
        (
            json!({ "version": 1, "biography": "Tab\there" }),
            "invalid_biography",
        ),
        (
            json!({ "version": 1, "biography": (["line"; 11].join("\n")) }),
            "invalid_biography",
        ),
    ];
    for (body, code) in cases {
        let response = app
            .mutate(
                Method::PATCH,
                "/api/v1/account/profile",
                &session,
                Some(&body),
            )
            .await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(response.error_code(), code, "{body}");
    }
    let profile = app.get("/api/v1/account/profile", &session).await;
    assert_eq!(profile.body, profile_body(jane, "jane", "", 1));
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_profile_updates_from_a_stale_version(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.register_verified("jane", "jane@example.com").await;
    let session = app.log_in("jane").await;
    let update = |version: i64, name: &str| json!({ "version": version, "display_name": name });

    let first = app
        .mutate(
            Method::PATCH,
            "/api/v1/account/profile",
            &session,
            Some(&update(1, "First")),
        )
        .await;
    assert_eq!(first.status, StatusCode::OK);
    for version in [1, 3] {
        let stale = app
            .mutate(
                Method::PATCH,
                "/api/v1/account/profile",
                &session,
                Some(&update(version, "Stale")),
            )
            .await;
        assert_eq!(stale.status, StatusCode::CONFLICT);
        assert_eq!(stale.error_code(), "profile_conflict");
        assert_eq!(
            stale.body["error"]["details"],
            json!({ "current_version": 2 })
        );
    }
    let profile = app.get("/api/v1/account/profile", &session).await;
    assert_eq!(profile.body, profile_body(jane, "First", "", 2));
}

#[sqlx::test(migrations = "../migrations")]
async fn applies_one_of_several_parallel_profile_updates(pool: PgPool) {
    let app = TestApp::new(pool);
    app.register_verified("jane", "jane@example.com").await;
    let session = app.log_in("jane").await;
    let bodies: Vec<Value> = (0..5)
        .map(|index| json!({ "version": 1, "display_name": format!("Jane {index}") }))
        .collect();

    let responses = join_all(bodies.iter().map(|body| {
        app.mutate(
            Method::PATCH,
            "/api/v1/account/profile",
            &session,
            Some(body),
        )
    }))
    .await;

    let saved: Vec<&ApiResponse> = responses
        .iter()
        .filter(|response| response.status == StatusCode::OK)
        .collect();
    let conflicts = responses
        .iter()
        .filter(|response| {
            response.status == StatusCode::CONFLICT && response.error_code() == "profile_conflict"
        })
        .count();
    assert_eq!((saved.len(), conflicts), (1, 4));
    let profile = app.get("/api/v1/account/profile", &session).await;
    assert_eq!(profile.body, saved[0].body);
    assert_eq!(profile.body["profile"]["version"], 2);
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_a_session_and_csrf_token_for_account_changes(pool: PgPool) {
    let app = TestApp::new(pool);
    app.register_verified("jane", "jane@example.com").await;
    let session = app.log_in("jane").await;
    let profile = json!({ "version": 1, "display_name": "Mallory" });
    let password = json!({ "current_password": PASSWORD, "new_password": NEW_PASSWORD });
    let featured = json!({ "badges": [] });
    let requests = [
        (Method::PATCH, "/api/v1/account/profile", Some(&profile)),
        (Method::POST, "/api/v1/account/password", Some(&password)),
        (
            Method::PUT,
            "/api/v1/account/badges/featured",
            Some(&featured),
        ),
        (Method::DELETE, "/api/v1/auth/sessions/others", None),
    ];

    for (method, path, body) in requests {
        let anonymous = app.send(method.clone(), path, None, body).await;
        let forged = app
            .send(
                method.clone(),
                path,
                Some((&session.cookie, Some(&"00".repeat(32)))),
                body,
            )
            .await;
        let missing = app
            .mutate_without_csrf(method.clone(), path, &session, body)
            .await;

        assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED, "{path}");
        assert_eq!(forged.error_code(), "csrf_token_invalid", "{path}");
        assert_eq!(missing.status, StatusCode::FORBIDDEN, "{path}");
    }
    for path in [
        "/api/v1/account/profile",
        "/api/v1/account/badges",
        "/api/v1/account",
    ] {
        assert_eq!(
            app.public_get(path).await.status,
            StatusCode::UNAUTHORIZED,
            "{path}"
        );
    }
    let unchanged = app.get("/api/v1/account/profile", &session).await;
    assert_eq!(unchanged.body["profile"]["display_name"], "jane");
    assert!(
        app.attempt_login("jane", PASSWORD)
            .await
            .status
            .is_success()
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_account_updates_per_account(pool: PgPool) {
    let app = TestApp::new(pool);
    app.register_verified("jane", "jane@example.com").await;
    app.register_verified("john", "john@example.com").await;
    let jane = app.log_in("jane").await;
    let john = app.log_in("john").await;
    let body = json!({ "version": 1, "biography": "Updated" });

    for version in 1..=30 {
        let body = json!({ "version": version, "biography": "Updated" });
        let response = app
            .mutate(Method::PATCH, "/api/v1/account/profile", &jane, Some(&body))
            .await;
        assert_eq!(response.status, StatusCode::OK);
    }
    let limited = app
        .mutate(Method::PATCH, "/api/v1/account/profile", &jane, Some(&body))
        .await;
    let featured_limited = app.feature(&jane, &[]).await;
    let other_account = app
        .mutate(Method::PATCH, "/api/v1/account/profile", &john, Some(&body))
        .await;

    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(limited.headers.contains_key(RETRY_AFTER));
    assert_eq!(featured_limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(other_account.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn changes_the_password_and_revokes_other_sessions(pool: PgPool) {
    let app = TestApp::new(pool);
    app.register_verified("jane", "jane@example.com").await;
    let current = app.log_in("jane").await;
    let other = app.log_in("jane").await;
    let third = app.log_in("jane").await;

    let response = app.change_password(&current, PASSWORD, NEW_PASSWORD).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.headers[CACHE_CONTROL], "no-store");
    assert_eq!(
        response.body,
        json!({ "revoked_sessions": 2, "revoked_bot_tokens": 0 })
    );
    assert_eq!(
        app.get("/api/v1/account", &current).await.status,
        StatusCode::OK
    );
    for revoked in [&other, &third] {
        assert_eq!(
            app.get("/api/v1/account", revoked).await.status,
            StatusCode::UNAUTHORIZED
        );
    }
    assert_eq!(
        app.attempt_login("jane", PASSWORD).await.error_code(),
        "invalid_credentials"
    );
    app.log_in_with("jane", NEW_PASSWORD).await;
    let stored: String = sqlx::query_scalar("SELECT password_hash FROM password_credentials")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert!(stored.starts_with("$argon2id$"));
    assert!(!stored.contains(NEW_PASSWORD));
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_password_changes(pool: PgPool) {
    let app = TestApp::new(pool);
    app.register_verified("jane", "jane@example.com").await;
    let session = app.log_in("jane").await;
    let other = app.log_in("jane").await;

    let cases = [
        (
            "correct horse battery stapler",
            NEW_PASSWORD,
            "incorrect_password",
        ),
        ("", NEW_PASSWORD, "incorrect_password"),
        (PASSWORD, "too short", "invalid_password"),
        (PASSWORD, PASSWORD, "password_unchanged"),
    ];
    for (current, new, code) in cases {
        let response = app.change_password(&session, current, new).await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{code}");
        assert_eq!(response.error_code(), code);
    }
    let malformed = app
        .mutate(
            Method::POST,
            "/api/v1/account/password",
            &session,
            Some(&json!({ "new_password": NEW_PASSWORD })),
        )
        .await;

    assert_eq!(malformed.error_code(), "invalid_request_body");
    assert_eq!(
        app.get("/api/v1/account", &other).await.status,
        StatusCode::OK
    );
    assert!(
        app.attempt_login("jane", PASSWORD)
            .await
            .status
            .is_success()
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_password_change_attempts_per_account(pool: PgPool) {
    let app = TestApp::new(pool);
    app.register_verified("jane", "jane@example.com").await;
    let first = app.log_in("jane").await;
    let second = app.log_in("jane").await;

    for _ in 0..5 {
        let response = app
            .change_password(&first, "wrong current password", NEW_PASSWORD)
            .await;
        assert_eq!(response.error_code(), "incorrect_password");
    }
    let limited = app.change_password(&second, PASSWORD, NEW_PASSWORD).await;

    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(limited.headers.contains_key(RETRY_AFTER));
    assert!(
        app.attempt_login("jane", PASSWORD)
            .await
            .status
            .is_success()
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn applies_exactly_one_of_two_concurrent_password_changes(pool: PgPool) {
    let app = TestApp::new(pool);
    app.register_verified("jane", "jane@example.com").await;
    let first = app.log_in("jane").await;
    let second = app.log_in("jane").await;

    let (one, two) = tokio::join!(
        app.change_password(&first, PASSWORD, NEW_PASSWORD),
        app.change_password(&second, PASSWORD, "yet another long passphrase"),
    );

    let statuses = [one.status, two.status];
    assert_eq!(
        statuses
            .iter()
            .filter(|status| **status == StatusCode::OK)
            .count(),
        1,
        "{} {}",
        one.body,
        two.body
    );
    let failed = if one.status == StatusCode::OK {
        &two
    } else {
        &one
    };
    assert!(
        ["password_changed", "incorrect_password", "unauthenticated"]
            .contains(&failed.error_code()),
        "{}",
        failed.body
    );
    let sessions: i64 = sqlx::query_scalar("SELECT count(*) FROM sessions")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(sessions, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn revokes_all_other_sessions_on_request(pool: PgPool) {
    let app = TestApp::new(pool);
    app.register_verified("jane", "jane@example.com").await;
    app.register_verified("john", "john@example.com").await;
    let current = app.log_in("jane").await;
    let other = app.log_in("jane").await;
    let john = app.log_in("john").await;

    let response = app
        .mutate(
            Method::DELETE,
            "/api/v1/auth/sessions/others",
            &current,
            None,
        )
        .await;
    let again = app
        .mutate(
            Method::DELETE,
            "/api/v1/auth/sessions/others",
            &current,
            None,
        )
        .await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body, json!({ "revoked_sessions": 1 }));
    assert_eq!(again.body, json!({ "revoked_sessions": 0 }));
    assert!(!response.headers.contains_key(SET_COOKIE));
    assert_eq!(
        app.get("/api/v1/account", &current).await.status,
        StatusCode::OK
    );
    assert_eq!(
        app.get("/api/v1/account", &other).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.get("/api/v1/account", &john).await.status,
        StatusCode::OK
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn awards_badges_once_and_records_their_origin(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.register_verified("jane", "jane@example.com").await;
    let admin = app.register_verified("admin_jo", "jo@example.com").await;

    app.award_with(BadgeAward {
        identity: jane,
        badge: Badge::Translator,
        origin: BadgeOrigin::Administrator(admin),
        valid_for: None,
        note: Some("  Translated the interface  ".to_owned()),
    })
    .await
    .unwrap();
    let duplicate = app.award(jane, Badge::Translator).await;
    let (origin, awarded_by, note): (String, Option<Uuid>, Option<String>) = sqlx::query_as(
        "SELECT origin, awarded_by, note FROM identity_badges WHERE badge = 'translator'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();

    assert!(matches!(duplicate, Err(AwardBadgeError::AlreadyAwarded)));
    assert_eq!(origin, "administrator");
    assert_eq!(awarded_by, Some(admin.as_uuid()));
    assert_eq!(note.as_deref(), Some("Translated the interface"));
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_badge_awards(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.register_verified("jane", "jane@example.com").await;
    let award = |badge, valid_for, note: Option<&str>| BadgeAward {
        identity: jane,
        badge,
        origin: BadgeOrigin::System,
        valid_for,
        note: note.map(str::to_owned),
    };

    let bot = app.award_with(award(Badge::Bot, None, None)).await;
    let expiring_historical = app
        .award_with(award(
            Badge::SummitPioneer,
            Some(Duration::from_secs(60)),
            None,
        ))
        .await;
    let zero_validity = app
        .award_with(award(Badge::Summit, Some(Duration::ZERO), None))
        .await;
    let blank_note = app.award_with(award(Badge::Summit, None, Some("  "))).await;
    let unknown = app
        .award_with(BadgeAward {
            identity: rhemon_api::accounts::IdentityId::generate(),
            ..award(Badge::Summit, None, None)
        })
        .await;

    assert!(matches!(bot, Err(AwardBadgeError::NotAwardable)));
    assert!(matches!(
        expiring_historical,
        Err(AwardBadgeError::PermanentBadgeCannotExpire)
    ));
    assert!(matches!(
        zero_validity,
        Err(AwardBadgeError::InvalidValidity)
    ));
    assert!(matches!(blank_note, Err(AwardBadgeError::InvalidNote)));
    assert!(matches!(unknown, Err(AwardBadgeError::UnknownIdentity)));
    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM identity_badges")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(stored, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn revokes_badges_with_an_auditable_note(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.register_verified("jane", "jane@example.com").await;
    let admin = app.register_verified("admin_jo", "jo@example.com").await;
    app.award(jane, Badge::FoundingContributor).await.unwrap();

    let without_note = app
        .revoke(jane, Badge::FoundingContributor, admin, " ")
        .await;
    app.revoke(jane, Badge::FoundingContributor, admin, "Awarded in error")
        .await
        .unwrap();
    let again = app
        .revoke(jane, Badge::FoundingContributor, admin, "Awarded in error")
        .await;
    let held = list_held_badges(&app.pool, jane, IdentityKind::User)
        .await
        .unwrap();
    let (reason, ended_by, note): (String, Uuid, String) = sqlx::query_as(
        "SELECT end_reason, ended_by, end_note FROM identity_badges WHERE ended_at IS NOT NULL",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();

    assert!(matches!(without_note, Err(RevokeBadgeError::InvalidNote)));
    assert!(matches!(again, Err(RevokeBadgeError::NotAwarded)));
    assert!(held.is_empty());
    assert_eq!(reason, "revoked");
    assert_eq!(ended_by, admin.as_uuid());
    assert_eq!(note, "Awarded in error");
    app.award(jane, Badge::FoundingContributor).await.unwrap();
    let history: i64 = sqlx::query_scalar("SELECT count(*) FROM identity_badges")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(history, 2);
}

#[sqlx::test(migrations = "../migrations")]
async fn expired_badges_disappear_and_can_be_awarded_again(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.register_verified("jane", "jane@example.com").await;
    app.award_with(BadgeAward {
        identity: jane,
        badge: Badge::Summit,
        origin: BadgeOrigin::System,
        valid_for: Some(Duration::from_secs(3600)),
        note: None,
    })
    .await
    .unwrap();
    let session = app.log_in("jane").await;
    let active = app.get("/api/v1/account/badges", &session).await;

    sqlx::query(
        "UPDATE identity_badges
         SET awarded_at = now() - interval '2 hours', expires_at = now() - interval '1 hour'",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    let expired = app.get("/api/v1/account/badges", &session).await;
    let renewed = app.award(jane, Badge::Summit).await;
    let reasons: Vec<Option<String>> =
        sqlx::query_scalar("SELECT end_reason FROM identity_badges ORDER BY awarded_at")
            .fetch_all(&app.pool)
            .await
            .unwrap();

    assert!(active.body["badges"][0]["expires_at"].is_string());
    assert_eq!(badge_ids(&expired, "own"), Vec::<String>::new());
    assert!(renewed.is_ok());
    assert_eq!(reasons, [Some("superseded".to_owned()), None]);
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_own_badges_in_catalog_order(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.register_verified("jane", "jane@example.com").await;
    let session = app.log_in("jane").await;
    let empty = app.get("/api/v1/account/badges", &session).await;
    for badge in [Badge::Summit, Badge::Staff, Badge::FoundingContributor] {
        app.award(jane, badge).await.unwrap();
    }

    let response = app.get("/api/v1/account/badges", &session).await;

    assert_eq!(empty.body, json!({ "badges": [], "featured_limit": 3 }));
    assert_eq!(response.headers[CACHE_CONTROL], "no-store");
    assert_eq!(
        badge_ids(&response, "own"),
        ["staff", "founding_contributor", "summit"]
    );
    let staff = &response.body["badges"][0];
    assert_eq!(staff["name"], "Staff");
    assert_eq!(staff["category"], "official");
    assert_eq!(staff["selectable"], false);
    assert_eq!(staff["shown_with_name"], true);
    assert!(staff["awarded_at"].as_str().unwrap().ends_with('Z'));
    assert_eq!(staff["expires_at"], Value::Null);
    assert_eq!(response.body["badges"][1]["selectable"], true);
    assert_eq!(response.body["badges"][1]["shown_with_name"], false);
}

#[sqlx::test(migrations = "../migrations")]
async fn selects_badges_shown_next_to_the_name(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.register_verified("jane", "jane@example.com").await;
    let session = app.log_in("jane").await;
    for badge in [
        Badge::Moderator,
        Badge::FoundingContributor,
        Badge::StudioCreator,
        Badge::Translator,
        Badge::Summit,
    ] {
        app.award(jane, badge).await.unwrap();
    }

    let selected = app
        .feature(&session, &["translator", "founding_contributor"])
        .await;
    let shown: Vec<&str> = selected.body["badges"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|badge| badge["shown_with_name"] == true)
        .map(|badge| badge["id"].as_str().unwrap())
        .collect();
    let cleared = app.feature(&session, &[]).await;
    let still_shown: Vec<&str> = cleared.body["badges"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|badge| badge["shown_with_name"] == true)
        .map(|badge| badge["id"].as_str().unwrap())
        .collect();

    assert_eq!(selected.status, StatusCode::OK);
    assert_eq!(shown, ["moderator", "founding_contributor", "translator"]);
    assert_eq!(still_shown, ["moderator"]);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_manipulated_badge_selections(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.register_verified("jane", "jane@example.com").await;
    let john = app.register_verified("john", "john@example.com").await;
    let session = app.log_in("jane").await;
    for badge in [
        Badge::Staff,
        Badge::FoundingContributor,
        Badge::StudioCreator,
        Badge::Translator,
        Badge::Summit,
    ] {
        app.award(jane, badge).await.unwrap();
    }
    app.award(john, Badge::WidgetDeveloper).await.unwrap();
    app.award(jane, Badge::WidgetDeveloper).await.unwrap();
    app.revoke(jane, Badge::WidgetDeveloper, john, "Correction")
        .await
        .unwrap();

    let selections: [&[&str]; 7] = [
        &["staff"],
        &["moderator"],
        &["widget_developer"],
        &["bot"],
        &["founder"],
        &["studio_creator", "studio_creator"],
        &[
            "founding_contributor",
            "studio_creator",
            "translator",
            "summit",
        ],
    ];
    for selection in selections {
        let response = app.feature(&session, selection).await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{selection:?}");
        assert_eq!(response.error_code(), "invalid_featured_badges");
    }
    let self_grant = app
        .mutate(
            Method::POST,
            "/api/v1/account/badges",
            &session,
            Some(&json!({ "badge": "moderator" })),
        )
        .await;
    let held = list_held_badges(&app.pool, jane, IdentityKind::User)
        .await
        .unwrap();
    let featured: i64 = sqlx::query_scalar("SELECT count(*) FROM identity_badges WHERE featured")
        .fetch_one(&app.pool)
        .await
        .unwrap();

    assert_eq!(self_grant.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(held.len(), 5);
    assert!(held.iter().all(|held| held.badge != Badge::Moderator));
    assert_eq!(featured, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn exposes_only_public_profile_data(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.register_verified("jane", "jane@example.com").await;
    let admin = app.register_verified("admin_jo", "jo@example.com").await;
    let session = app.log_in("jane").await;
    app.mutate(
        Method::PATCH,
        "/api/v1/account/profile",
        &session,
        Some(&json!({
            "version": 1,
            "display_name": "Jane Doe",
            "biography": "Cartographer.",
        })),
    )
    .await;
    app.award_with(BadgeAward {
        identity: jane,
        badge: Badge::StudioCreator,
        origin: BadgeOrigin::Administrator(admin),
        valid_for: Some(Duration::from_secs(3600)),
        note: Some("Internal reasoning".to_owned()),
    })
    .await
    .unwrap();
    app.award(jane, Badge::Moderator).await.unwrap();
    app.feature(&session, &["studio_creator"]).await;

    let response = app.public_get("/api/v1/users/Jane").await;

    assert_eq!(response.status, StatusCode::OK);
    let user = &response.body["user"];
    let registered_at = user["registered_at"].as_str().unwrap();
    assert_eq!(
        response.body,
        json!({ "user": {
            "username": "jane",
            "display_name": "Jane Doe",
            "biography": "Cartographer.",
            "default_avatar_color": default_avatar_color(jane),
            "avatar": null,
            "registered_at": registered_at,
            "badges": [
                {
                    "id": "moderator",
                    "name": "Moderator",
                    "description": "Moderates content and discussions on Rhemon.",
                    "category": "official",
                    "shown_with_name": true,
                },
                {
                    "id": "studio_creator",
                    "name": "Studio Creator",
                    "description": "Recognized for outstanding article designs made in Studio.",
                    "category": "community",
                    "shown_with_name": true,
                },
            ],
        }})
    );
    let text = response.body.to_string();
    for private in [
        "jane@example.com",
        "Internal reasoning",
        &admin.as_uuid().to_string(),
        &jane.as_uuid().to_string(),
        "RhemonTest",
    ] {
        assert!(!text.contains(private), "{private}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn revalidates_public_profiles(pool: PgPool) {
    let app = TestApp::new(pool);
    app.register_verified("jane", "jane@example.com").await;
    let session = app.log_in("jane").await;
    let path = "/api/v1/users/jane";

    let first = app.public_get(path).await;
    let entity_tag = first.headers[ETAG].to_str().unwrap().to_owned();
    let unchanged = app.revalidate(path, &entity_tag).await;
    app.mutate(
        Method::PATCH,
        "/api/v1/account/profile",
        &session,
        Some(&json!({ "version": 1, "display_name": "Jane Doe" })),
    )
    .await;
    let changed = app.revalidate(path, &entity_tag).await;

    assert_eq!(first.headers[CACHE_CONTROL], "public, max-age=60");
    assert_eq!(unchanged.status, StatusCode::NOT_MODIFIED);
    assert_eq!(changed.status, StatusCode::OK);
    assert_eq!(changed.body["user"]["display_name"], "Jane Doe");
}

#[sqlx::test(migrations = "../migrations")]
async fn hides_unavailable_accounts_without_distinction(pool: PgPool) {
    let app = TestApp::new(pool);
    app.register("pending", "pending@example.com").await;
    let deleted = app
        .register_verified("deleted", "deleted@example.com")
        .await;
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(deleted)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, 'organization', 'acme')")
        .bind(Uuid::now_v7())
        .execute(&app.pool)
        .await
        .unwrap();
    let unknown = app.public_get("/api/v1/users/nobody").await;

    for path in [
        "/api/v1/users/pending",
        "/api/v1/users/deleted",
        "/api/v1/users/acme",
        "/api/v1/users/a",
        "/api/v1/users/admin",
    ] {
        let response = app.public_get(path).await;
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(response.error_code(), "not_found");
        assert_eq!(response.body, unknown.body, "{path}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn derives_the_bot_badge_for_bot_identities(pool: PgPool) {
    let app = TestApp::new(pool);
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, 'bot', 'helper_bot')")
        .bind(id)
        .execute(&app.pool)
        .await
        .unwrap();

    let response = app.public_get("/api/v1/users/helper_bot").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.body["user"]["display_name"], "helper_bot");
    assert_eq!(
        response.body["user"]["default_avatar_color"],
        id.as_bytes()[15] % 8
    );
    assert_eq!(badge_ids(&response, "public"), ["bot"]);
    assert_eq!(response.body["user"]["badges"][0]["shown_with_name"], true);
}

#[sqlx::test(migrations = "../migrations")]
async fn badges_grant_no_permissions_or_access_to_other_accounts(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.register_verified("jane", "jane@example.com").await;
    app.register_verified("john", "john@example.com").await;
    for badge in Badge::ALL.into_iter().filter(|badge| badge.is_awardable()) {
        app.award(jane, badge).await.unwrap();
    }
    let jane_session = app.log_in("jane").await;
    let john_session = app.log_in("john").await;
    let john_session_id: Uuid = sqlx::query_scalar(
        "SELECT sessions.id FROM sessions
         JOIN identities ON identities.id = sessions.user_id
         WHERE identities.username = 'john'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();

    let revoke_foreign = app
        .mutate(
            Method::DELETE,
            &format!("/api/v1/auth/sessions/{john_session_id}"),
            &jane_session,
            None,
        )
        .await;
    let account = app.get("/api/v1/account", &jane_session).await;
    let permissions = app.get("/api/v1/account/permissions", &jane_session).await;
    let create_role = app
        .mutate(
            Method::POST,
            "/api/v1/roles",
            &jane_session,
            Some(&json!({ "name": "Badge holders" })),
        )
        .await;

    assert_eq!(revoke_foreign.status, StatusCode::NOT_FOUND);
    assert_eq!(permissions.status, StatusCode::OK);
    assert_eq!(permissions.body["roles"], json!([]));
    assert_eq!(permissions.body["permissions"], json!([]));
    for path in ["/api/v1/roles", "/api/v1/audit-log"] {
        assert_eq!(
            app.get(path, &jane_session).await.status,
            StatusCode::FORBIDDEN,
            "{path}"
        );
    }
    assert_eq!(create_role.status, StatusCode::FORBIDDEN);
    assert_eq!(
        app.get("/api/v1/account", &john_session).await.status,
        StatusCode::OK
    );
    assert_eq!(
        account.body["account"]["default_avatar_color"],
        default_avatar_color(jane)
    );
    let keys: Vec<&str> = account.body["account"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        [
            "default_avatar_color",
            "display_name",
            "email",
            "email_verified",
            "id",
            "registered_at",
            "username"
        ]
    );
}
