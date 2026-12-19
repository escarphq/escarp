// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{net::SocketAddr, num::NonZeroUsize};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{
        HeaderMap, Request, StatusCode,
        header::{CONTENT_TYPE, RETRY_AFTER},
    },
};
use escarp_api::{
    accounts::{Username, find_public_profile_by_username},
    app::build_router,
    client_ip::TrustedProxies,
    config::{ArticleConfig, EmailVerificationConfig, RegistrationConfig, SessionConfig},
    state::AppState,
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

const CLIENT: &str = "198.51.100.7";
const PASSWORD: &str = "correct horse battery staple";
const UNLIMITED_REQUESTS: u32 = 1_000;

fn router(pool: PgPool, rate_limit_requests: u32) -> Router {
    let config = RegistrationConfig {
        rate_limit_requests,
        ..RegistrationConfig::default()
    };
    build_router(AppState::new(
        pool,
        &config,
        &EmailVerificationConfig::default(),
        &SessionConfig::default(),
        &ArticleConfig::default(),
        TrustedProxies::default(),
        None,
    ))
}

struct ApiResponse {
    status: StatusCode,
    headers: HeaderMap,
    body: Value,
}

async fn send_registration(router: &Router, client: &str, request: Request<Body>) -> ApiResponse {
    let mut request = request;
    let peer = SocketAddr::new(client.parse().unwrap(), 50_000);
    request.extensions_mut().insert(ConnectInfo(peer));

    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    ApiResponse {
        status,
        headers,
        body: serde_json::from_slice(&bytes).unwrap(),
    }
}

fn registration_request(body: &str) -> Request<Body> {
    Request::post("/api/v1/auth/register")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_owned()))
        .unwrap()
}

async fn post_register(router: &Router, client: &str, body: &Value) -> ApiResponse {
    send_registration(router, client, registration_request(&body.to_string())).await
}

fn registration_body(username: &str, email: &str) -> Value {
    json!({
        "username": username,
        "email": email,
        "password": PASSWORD,
    })
}

#[sqlx::test(migrations = "../migrations")]
async fn registers_a_user_without_revealing_account_details(pool: PgPool) {
    let router = router(pool.clone(), UNLIMITED_REQUESTS);

    let response = post_register(
        &router,
        CLIENT,
        &registration_body("Jane_Doe", "jane@example.com"),
    )
    .await;

    assert_eq!(response.status, StatusCode::ACCEPTED);
    assert_eq!(response.body, json!({ "status": "pending_verification" }));

    let profile = find_public_profile_by_username(&pool, &Username::parse("jane_doe").unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(profile.display_name, "jane_doe");
}

#[sqlx::test(migrations = "../migrations")]
async fn accepts_explicit_display_names_and_unicode_passwords(pool: PgPool) {
    let router = router(pool.clone(), UNLIMITED_REQUESTS);

    let response = post_register(
        &router,
        CLIENT,
        &json!({
            "username": "jane",
            "display_name": "Jane 🦊",
            "email": "jane@example.com",
            "password": "🦊🦊🦊🦊🦊 Füchse im Wald",
        }),
    )
    .await;

    assert_eq!(response.status, StatusCode::ACCEPTED);
    let profile = find_public_profile_by_username(&pool, &Username::parse("jane").unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(profile.display_name, "Jane 🦊");
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_input_with_stable_error_codes(pool: PgPool) {
    let router = router(pool.clone(), UNLIMITED_REQUESTS);
    let overlong_password = "x".repeat(129);
    let cases = [
        (
            registration_body("ab", "jane@example.com"),
            "invalid_username",
        ),
        (
            registration_body("jane..doe", "jane@example.com"),
            "invalid_username",
        ),
        (
            registration_body("Admin", "jane@example.com"),
            "username_reserved",
        ),
        (
            registration_body("rhemon", "jane@example.com"),
            "username_reserved",
        ),
        (
            registration_body("Rhemon", "jane@example.com"),
            "username_reserved",
        ),
        (
            registration_body("RHEMON", "jane@example.com"),
            "username_reserved",
        ),
        (
            registration_body("rhe.mon", "jane@example.com"),
            "username_reserved",
        ),
        (registration_body("jane", "jane@localhost"), "invalid_email"),
        (
            registration_body("jane", "Jane <jane@example.com>"),
            "invalid_email",
        ),
        (
            json!({ "username": "jane", "display_name": " \u{200B} ", "email": "jane@example.com", "password": PASSWORD }),
            "invalid_display_name",
        ),
        (
            json!({ "username": "jane", "display_name": "Jane\u{202E}", "email": "jane@example.com", "password": PASSWORD }),
            "invalid_display_name",
        ),
        (
            json!({ "username": "jane", "email": "jane@example.com", "password": "fourteen chars" }),
            "invalid_password",
        ),
        (
            json!({ "username": "jane", "email": "jane@example.com", "password": overlong_password }),
            "invalid_password",
        ),
        (
            json!({ "username": "jane", "email": "jane@example.com" }),
            "invalid_request_body",
        ),
        (
            json!({ "username": "jane", "email": "jane@example.com", "password": 123456789012345_u64 }),
            "invalid_request_body",
        ),
    ];

    for (body, expected_code) in cases {
        let response = post_register(&router, CLIENT, &body).await;

        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(response.body["error"]["code"], expected_code, "{body}");
        let text = response.body.to_string();
        assert!(!text.contains(PASSWORD) && !text.contains(&overlong_password));
        assert!(!text.contains("jane@"));
    }

    let malformed = send_registration(&router, CLIENT, registration_request("{")).await;
    assert_eq!(malformed.status, StatusCode::BAD_REQUEST);
    assert_eq!(malformed.body["error"]["code"], "invalid_request_body");

    let accounts: i64 = sqlx::query_scalar("SELECT count(*) FROM identities")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(accounts, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn reports_taken_usernames(pool: PgPool) {
    let router = router(pool, UNLIMITED_REQUESTS);
    post_register(
        &router,
        CLIENT,
        &registration_body("jane", "jane@example.com"),
    )
    .await;

    let response = post_register(
        &router,
        CLIENT,
        &registration_body("JANE", "other@example.com"),
    )
    .await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(response.body["error"]["code"], "username_taken");
}

#[sqlx::test(migrations = "../migrations")]
async fn does_not_reveal_registered_email_addresses(pool: PgPool) {
    let router = router(pool.clone(), UNLIMITED_REQUESTS);
    let first = post_register(
        &router,
        CLIENT,
        &registration_body("jane", "jane@example.com"),
    )
    .await;

    let duplicate = post_register(
        &router,
        CLIENT,
        &registration_body("john", "Jane@Example.com"),
    )
    .await;

    assert_eq!(duplicate.status, first.status);
    assert_eq!(duplicate.body, first.body);
    let john = find_public_profile_by_username(&pool, &Username::parse("john").unwrap())
        .await
        .unwrap();
    assert!(john.is_some());
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_registrations_beyond_the_hashing_capacity(pool: PgPool) {
    let config = RegistrationConfig {
        rate_limit_requests: UNLIMITED_REQUESTS,
        password_hashing_concurrency: NonZeroUsize::MIN,
        password_hashing_queue_limit: 0,
        ..RegistrationConfig::default()
    };
    let router = build_router(AppState::new(
        pool,
        &config,
        &EmailVerificationConfig::default(),
        &SessionConfig::default(),
        &ArticleConfig::default(),
        TrustedProxies::default(),
        None,
    ));
    let jane = registration_body("jane", "jane@example.com");
    let john = registration_body("john", "john@example.com");
    let jack = registration_body("jack", "jack@example.com");

    let responses = tokio::join!(
        post_register(&router, CLIENT, &jane),
        post_register(&router, CLIENT, &john),
        post_register(&router, CLIENT, &jack),
    );

    let responses = [responses.0, responses.1, responses.2];
    let busy: Vec<_> = responses
        .iter()
        .filter(|response| response.status == StatusCode::SERVICE_UNAVAILABLE)
        .collect();
    assert!(
        responses
            .iter()
            .any(|response| response.status == StatusCode::ACCEPTED)
    );
    assert!(!busy.is_empty());
    for response in busy {
        assert_eq!(response.body["error"]["code"], "service_busy");
        assert!(response.headers.contains_key(RETRY_AFTER));
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_registration_attempts_per_client(pool: PgPool) {
    let router = router(pool, 2);
    let invalid = registration_body("ab", "jane@example.com");

    for _ in 0..2 {
        let response = post_register(&router, CLIENT, &invalid).await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST);
    }
    let limited = post_register(
        &router,
        CLIENT,
        &registration_body("jane", "jane@example.com"),
    )
    .await;

    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(limited.body["error"]["code"], "rate_limited");
    let retry_after: u64 = limited.headers[RETRY_AFTER]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!((1..=3600).contains(&retry_after));

    let other_client = post_register(
        &router,
        "198.51.100.8",
        &registration_body("jane", "jane@example.com"),
    )
    .await;
    assert_eq!(other_client.status, StatusCode::ACCEPTED);
}

#[sqlx::test(migrations = "../migrations")]
async fn ignores_forwarded_addresses_from_untrusted_peers(pool: PgPool) {
    let router = router(pool, 1);

    let mut statuses = Vec::new();
    for forwarded in ["203.0.113.1", "203.0.113.2"] {
        let request = Request::post("/api/v1/auth/register")
            .header(CONTENT_TYPE, "application/json")
            .header("x-forwarded-for", forwarded)
            .body(Body::from(
                registration_body("ab", "jane@example.com").to_string(),
            ))
            .unwrap();
        statuses.push(send_registration(&router, CLIENT, request).await.status);
    }

    assert_eq!(
        statuses,
        [StatusCode::BAD_REQUEST, StatusCode::TOO_MANY_REQUESTS]
    );
}
