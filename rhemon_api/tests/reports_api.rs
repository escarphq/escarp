// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
    time::Duration,
};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{
        Method, Request, StatusCode,
        header::{CACHE_CONTROL, CONTENT_TYPE, COOKIE, SET_COOKIE},
    },
};
use http_body_util::BodyExt;
use rhemon_api::{
    accounts::{
        EmailAddress, EmailVerificationLimits, IdentityId, RecipientHashKey,
        confirm_email_verification, issue_email_verification,
    },
    app::build_router,
    client_ip::TrustedProxies,
    config::{
        ArticleConfig, EmailVerificationConfig, RegistrationConfig, ReportConfig, SessionConfig,
    },
    permissions::grant_administrator,
    reports::ReportEncryptionKey,
    state::AppState,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use url::Url;
use uuid::Uuid;

const PASSWORD: &str = "correct horse battery staple";
const UNLIMITED_REQUESTS: u32 = 1_000;
const KEY: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
const OTHER_KEY: &str = "ffeeddccbbaa99887766554433221100ffeeddccbbaa99887766554433221100";
const DESCRIPTION: &str =
    "The photograph on this page is my work and was published without my consent.";
const TARGET_URL: &str = "https://rhemon.example/wiki/en:secret-topic";
const CONTACT_EMAIL: &str = "reporter@example.org";

#[derive(Clone)]
struct TestApp {
    router: Router,
    pool: PgPool,
    next_client: Arc<AtomicU8>,
}

#[derive(Debug)]
struct ApiResponse {
    status: StatusCode,
    cache_control: Option<String>,
    body: Value,
}

impl ApiResponse {
    fn error_code(&self) -> &str {
        self.body["error"]["code"].as_str().unwrap()
    }
}

#[derive(Clone)]
struct Session {
    cookie: String,
    csrf_token: String,
}

struct RequestOptions<'a> {
    method: Method,
    path: String,
    session: Option<&'a Session>,
    csrf: bool,
    headers: Vec<(&'static str, &'static str)>,
    content_type: Option<&'static str>,
    body: Option<Vec<u8>>,
    client: Option<IpAddr>,
}

fn report_config(key: Option<&str>) -> ReportConfig {
    ReportConfig {
        email: Some(EmailAddress::parse("Reports@Rhemon.example").unwrap()),
        url: Some(Url::parse("https://rhemon.example/report").unwrap()),
        encryption_key: key.map(|key| ReportEncryptionKey::from_hex(key).unwrap()),
    }
}

fn valid_report() -> Value {
    json!({
        "category": "copyright",
        "target_url": TARGET_URL,
        "description": DESCRIPTION,
        "contact_email": CONTACT_EMAIL,
    })
}

async fn count(pool: &PgPool, query: &'static str) -> i64 {
    sqlx::query_scalar(query).fetch_one(pool).await.unwrap()
}

impl TestApp {
    fn new(pool: PgPool) -> Self {
        Self::with_reports(pool, &report_config(Some(KEY)))
    }

    fn with_reports(pool: PgPool, reports: &ReportConfig) -> Self {
        let registration = RegistrationConfig {
            rate_limit_requests: UNLIMITED_REQUESTS,
            ..RegistrationConfig::default()
        };
        let sessions = SessionConfig {
            login_rate_limit_requests: UNLIMITED_REQUESTS,
            login_identifier_limit: UNLIMITED_REQUESTS,
            ..SessionConfig::default()
        };
        let router = build_router(
            AppState::new(
                pool.clone(),
                &registration,
                &EmailVerificationConfig::default(),
                &sessions,
                &ArticleConfig::default(),
                TrustedProxies::default(),
                None,
            )
            .with_reports(reports),
        );
        Self {
            router,
            pool,
            next_client: Arc::new(AtomicU8::new(1)),
        }
    }

    fn fresh_client(&self) -> IpAddr {
        IpAddr::V4(Ipv4Addr::new(
            198,
            51,
            100,
            self.next_client.fetch_add(1, Ordering::Relaxed),
        ))
    }

    async fn request(&self, options: RequestOptions<'_>) -> ApiResponse {
        let mut builder = Request::builder().method(options.method).uri(options.path);
        if let Some(session) = options.session {
            builder = builder.header(COOKIE, &session.cookie);
            if options.csrf {
                builder = builder.header("x-csrf-token", &session.csrf_token);
            }
        }
        for (name, value) in options.headers {
            builder = builder.header(name, value);
        }
        if let Some(content_type) = options.content_type {
            builder = builder.header(CONTENT_TYPE, content_type);
        }
        let mut request = builder
            .body(Body::from(options.body.unwrap_or_default()))
            .unwrap();
        let client = options.client.unwrap_or_else(|| self.fresh_client());
        request
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::new(client, 50_000)));

        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let cache_control = response
            .headers()
            .get(CACHE_CONTROL)
            .map(|value| value.to_str().unwrap().to_owned());
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        ApiResponse {
            status,
            cache_control,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        }
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        session: Option<&Session>,
        csrf: bool,
        body: Option<Value>,
    ) -> ApiResponse {
        self.request(RequestOptions {
            method,
            path: path.to_owned(),
            session,
            csrf,
            headers: Vec::new(),
            content_type: body.as_ref().map(|_| "application/json"),
            body: body.map(|body| body.to_string().into_bytes()),
            client: None,
        })
        .await
    }

    async fn get(&self, path: &str, session: &Session) -> ApiResponse {
        self.send(Method::GET, path, Some(session), false, None)
            .await
    }

    async fn change(
        &self,
        method: Method,
        path: &str,
        session: &Session,
        body: Option<Value>,
    ) -> ApiResponse {
        self.send(method, path, Some(session), true, body).await
    }

    async fn post_report(
        &self,
        content_type: Option<&'static str>,
        headers: Vec<(&'static str, &'static str)>,
        body: &str,
        client: Option<IpAddr>,
    ) -> ApiResponse {
        self.request(RequestOptions {
            method: Method::POST,
            path: "/api/v1/reports".to_owned(),
            session: None,
            csrf: false,
            headers,
            content_type,
            body: Some(body.as_bytes().to_vec()),
            client,
        })
        .await
    }

    async fn submit_with_headers(
        &self,
        body: &Value,
        headers: Vec<(&'static str, &'static str)>,
    ) -> ApiResponse {
        self.post_report(Some("application/json"), headers, &body.to_string(), None)
            .await
    }

    async fn submit(&self, body: &Value) -> ApiResponse {
        self.submit_with_headers(body, Vec::new()).await
    }

    async fn submit_valid(&self) -> String {
        let response = self.submit(&valid_report()).await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        response.body["case_reference"].as_str().unwrap().to_owned()
    }

    async fn register_verified(&self, username: &str) {
        let body = json!({
            "username": username,
            "email": format!("{username}@example.com"),
            "password": PASSWORD,
        });
        let response = self
            .send(
                Method::POST,
                "/api/v1/auth/register",
                None,
                false,
                Some(body),
            )
            .await;
        assert_eq!(response.status, StatusCode::ACCEPTED);
        let identity_id: IdentityId = sqlx::query_scalar(
            "SELECT users.id FROM users JOIN identities ON identities.id = users.id
             WHERE identities.username = $1",
        )
        .bind(username)
        .fetch_one(&self.pool)
        .await
        .unwrap();
        let limits = EmailVerificationLimits {
            per_recipient: UNLIMITED_REQUESTS,
            per_account: UNLIMITED_REQUESTS,
            window: Duration::from_secs(3600),
        };
        let key = RecipientHashKey::from_hex(&"5e".repeat(32)).unwrap();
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
    }

    async fn log_in(&self, username: &str) -> Session {
        let body = json!({ "identifier": username, "password": PASSWORD });
        let mut request = Request::builder()
            .method(Method::POST)
            .uri("/api/v1/auth/login")
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        request.extensions_mut().insert(ConnectInfo(SocketAddr::new(
            "203.0.113.9".parse().unwrap(),
            50_000,
        )));
        let response = self.router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let cookie = response.headers()[SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        Session {
            cookie,
            csrf_token: body["csrf_token"].as_str().unwrap().to_owned(),
        }
    }

    async fn administrator(&self, username: &str) -> Session {
        self.register_verified(username).await;
        grant_administrator(&self.pool, username).await.unwrap();
        self.log_in(username).await
    }

    async fn member(&self, username: &str) -> Session {
        self.register_verified(username).await;
        self.log_in(username).await
    }

    async fn event(&self, session: &Session, reference: &str, body: Value) -> ApiResponse {
        self.change(
            Method::POST,
            &format!("/api/v1/reports/{reference}/events"),
            session,
            Some(body),
        )
        .await
    }

    async fn show(&self, session: &Session, reference: &str) -> ApiResponse {
        self.get(&format!("/api/v1/reports/{reference}"), session)
            .await
    }
}

async fn current_year(pool: &PgPool) -> i32 {
    sqlx::query_scalar("SELECT EXTRACT(YEAR FROM now() AT TIME ZONE 'UTC')::integer")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn reports_the_contact_options(pool: PgPool) {
    let unconfigured = TestApp::with_reports(pool.clone(), &ReportConfig::default());
    let response = unconfigured
        .send(Method::GET, "/api/v1/reports/contact", None, false, None)
        .await;
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.body,
        json!({ "email": null, "url": null, "form": false })
    );
    assert_eq!(
        response.cache_control.as_deref(),
        Some("public, max-age=300")
    );

    let configured = TestApp::new(pool.clone());
    let response = configured
        .send(Method::GET, "/api/v1/reports/contact", None, false, None)
        .await;
    assert_eq!(
        response.body,
        json!({
            "email": "reports@rhemon.example",
            "url": "https://rhemon.example/report",
            "form": true
        })
    );

    let without_key = TestApp::with_reports(pool, &report_config(None));
    let response = without_key
        .send(Method::GET, "/api/v1/reports/contact", None, false, None)
        .await;
    assert_eq!(response.body["form"], false);
    assert_eq!(response.body["email"], "reports@rhemon.example");
}

#[sqlx::test(migrations = "../migrations")]
async fn numbers_cases_per_year_without_gaps(pool: PgPool) {
    let app = TestApp::new(pool);
    let year = current_year(&app.pool).await;

    let first = app.submit(&valid_report()).await;
    assert_eq!(first.status, StatusCode::CREATED);
    assert_eq!(first.cache_control.as_deref(), Some("no-store"));
    assert_eq!(first.body["case_reference"], format!("{year}-000001"));
    assert_eq!(app.submit_valid().await, format!("{year}-000002"));

    sqlx::query("UPDATE report_case_counters SET last_number = 41 WHERE year = $1")
        .bind(year)
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(app.submit_valid().await, format!("{year}-000042"));

    sqlx::query("INSERT INTO report_case_counters (year, last_number) VALUES ($1, 7)")
        .bind(year + 1)
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(app.submit_valid().await, format!("{year}-000043"));
}

#[sqlx::test(migrations = "../migrations")]
async fn numbers_concurrent_submissions_uniquely(pool: PgPool) {
    let app = TestApp::new(pool);

    let submissions: Vec<_> = (0..4)
        .map(|_| {
            let app = app.clone();
            tokio::spawn(async move { app.submit_valid().await })
        })
        .collect();
    let mut references = Vec::new();
    for submission in submissions {
        references.push(submission.await.unwrap());
    }
    references.sort();
    references.dedup();

    assert_eq!(references.len(), 4);
}

#[sqlx::test(migrations = "../migrations")]
async fn protects_submissions_against_foreign_origins(pool: PgPool) {
    let app = TestApp::new(pool);

    for headers in [
        vec![("origin", "https://evil.example")],
        vec![("origin", "null")],
        vec![("sec-fetch-site", "cross-site")],
    ] {
        let response = app.submit_with_headers(&valid_report(), headers).await;
        assert_eq!(response.status, StatusCode::FORBIDDEN);
        assert_eq!(response.error_code(), "origin_not_allowed");
    }
    for headers in [
        vec![("origin", "http://localhost:3000")],
        vec![("sec-fetch-site", "same-origin")],
        vec![],
    ] {
        let response = app.submit_with_headers(&valid_report(), headers).await;
        assert_eq!(response.status, StatusCode::CREATED);
    }
    assert_eq!(
        count(&app.pool, "SELECT count(*) FROM report_cases").await,
        3
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_a_json_body(pool: PgPool) {
    let app = TestApp::new(pool);
    let valid = valid_report().to_string();

    for content_type in [
        Some("text/plain"),
        Some("application/x-www-form-urlencoded"),
        None,
    ] {
        let response = app
            .post_report(content_type, Vec::new(), &valid, None)
            .await;
        assert_eq!(response.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    for body in ["{", "[]", "{\"category\":\"other\"}"] {
        let response = app
            .post_report(Some("application/json"), Vec::new(), body, None)
            .await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(response.error_code(), "invalid_request_body");
    }
    let mut unknown = valid_report();
    unknown["extra"] = json!(true);
    assert_eq!(
        app.submit(&unknown).await.error_code(),
        "invalid_request_body"
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn names_the_invalid_field(pool: PgPool) {
    let app = TestApp::new(pool);
    let cases = [
        ("category", json!("trademark")),
        ("target_url", json!("javascript:alert(1)")),
        ("target_url", json!("https://user:secret@rhemon.example/")),
        (
            "target_url",
            json!(format!("https://rhemon.example/{}", "a".repeat(2000))),
        ),
        ("description", json!("")),
        ("description", json!("   \u{200B}\n")),
        ("description", json!("text\u{202E}reversed")),
        ("description", json!("a".repeat(5001))),
        ("description", json!("line\n".repeat(101))),
        ("contact_email", json!("not-an-address")),
    ];

    for (field, value) in cases {
        let mut body = valid_report();
        body[field] = value;
        let response = app.submit(&body).await;

        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{field}");
        assert_eq!(response.error_code(), "invalid_report");
        assert_eq!(response.body["error"]["details"]["field"], field);
    }
    let mut multiline = valid_report();
    multiline["description"] = json!("First line\r\nSecond line");
    assert_eq!(app.submit(&multiline).await.status, StatusCode::CREATED);
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_submissions_per_client_address(pool: PgPool) {
    let app = TestApp::new(pool);
    let body = valid_report().to_string();
    let submit_from = |address: &'static str| {
        app.post_report(
            Some("application/json"),
            Vec::new(),
            &body,
            Some(address.parse().unwrap()),
        )
    };

    for _ in 0..5 {
        assert_eq!(
            submit_from("203.0.113.50").await.status,
            StatusCode::CREATED
        );
    }
    let limited = submit_from("203.0.113.50").await;
    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(limited.error_code(), "rate_limited");
    assert_eq!(
        submit_from("203.0.113.51").await.status,
        StatusCode::CREATED
    );
    assert_eq!(
        count(&app.pool, "SELECT count(*) FROM report_cases").await,
        6
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_submissions_without_an_encryption_key(pool: PgPool) {
    let app = TestApp::with_reports(pool, &report_config(None));

    let response = app.submit(&valid_report()).await;

    assert_eq!(response.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(response.error_code(), "reports_unavailable");
    assert_eq!(
        count(&app.pool, "SELECT count(*) FROM report_cases").await,
        0
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn stores_the_case_file_encrypted_and_bound_to_its_case(pool: PgPool) {
    let app = TestApp::new(pool);
    let first = app.submit_valid().await;
    let second = app.submit_valid().await;

    let (target, description, contact): (Vec<u8>, Vec<u8>, Vec<u8>) = sqlx::query_as(
        "SELECT target_url, description, contact_email FROM report_case_files
         JOIN report_cases ON report_cases.id = case_id WHERE case_reference = $1",
    )
    .bind(&first)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    for (sealed, plaintext) in [
        (&target, TARGET_URL),
        (&description, DESCRIPTION),
        (&contact, CONTACT_EMAIL),
    ] {
        assert_eq!(sealed[0], 1);
        assert_eq!(sealed.len(), 1 + 12 + plaintext.len() + 16);
        assert!(
            !sealed
                .windows(8)
                .any(|window| { plaintext.as_bytes().windows(8).any(|part| part == window) })
        );
    }

    let admin = app.administrator("alice").await;
    let shown = app.show(&admin, &first).await;
    assert_eq!(shown.status, StatusCode::OK, "{}", shown.body);
    assert_eq!(shown.body["case_file"]["description"], DESCRIPTION);
    assert_eq!(shown.body["case_file"]["target_url"], TARGET_URL);
    assert_eq!(shown.body["case_file"]["contact_email"], CONTACT_EMAIL);

    sqlx::query(
        "UPDATE report_case_files SET description = (
             SELECT description FROM report_case_files
             JOIN report_cases ON report_cases.id = case_id WHERE case_reference = $1)
         WHERE case_id = (SELECT id FROM report_cases WHERE case_reference = $2)",
    )
    .bind(&first)
    .bind(&second)
    .execute(&app.pool)
    .await
    .unwrap();
    let swapped = app.show(&admin, &second).await;
    assert_eq!(swapped.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(!swapped.body.to_string().contains(DESCRIPTION));

    let other_key = TestApp::with_reports(app.pool.clone(), &report_config(Some(OTHER_KEY)));
    let other_session = other_key.log_in("alice").await;
    let wrong_key = other_key.show(&other_session, &first).await;
    assert_eq!(wrong_key.status, StatusCode::INTERNAL_SERVER_ERROR);
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_the_permission_for_the_case_register(pool: PgPool) {
    let app = TestApp::new(pool);
    let reference = app.submit_valid().await;
    let admin = app.administrator("alice").await;
    let member = app.member("mallory").await;
    let case_path = format!("/api/v1/reports/{reference}");
    let events_path = format!("{case_path}/events");
    let file_path = format!("{case_path}/case-file");

    for path in ["/api/v1/reports", case_path.as_str()] {
        let anonymous = app.send(Method::GET, path, None, false, None).await;
        assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED, "{path}");
        let denied = app.get(path, &member).await;
        assert_eq!(denied.status, StatusCode::FORBIDDEN, "{path}");
        assert_eq!(denied.error_code(), "permission_denied");
    }
    let note = json!({ "kind": "note", "note": "text" });
    let anonymous_write = app
        .send(Method::POST, &events_path, None, true, Some(note.clone()))
        .await;
    assert_eq!(anonymous_write.status, StatusCode::UNAUTHORIZED);
    let denied_write = app
        .change(Method::POST, &events_path, &member, Some(note.clone()))
        .await;
    assert_eq!(denied_write.error_code(), "permission_denied");
    let denied_delete = app.change(Method::DELETE, &file_path, &member, None).await;
    assert_eq!(denied_delete.error_code(), "permission_denied");

    let without_csrf = app
        .send(Method::POST, &events_path, Some(&admin), false, Some(note))
        .await;
    assert_eq!(without_csrf.status, StatusCode::FORBIDDEN);
    assert_eq!(without_csrf.error_code(), "csrf_token_invalid");
    let delete_without_csrf = app
        .send(Method::DELETE, &file_path, Some(&admin), false, None)
        .await;
    assert_eq!(delete_without_csrf.error_code(), "csrf_token_invalid");
    assert_eq!(
        count(&app.pool, "SELECT count(*) FROM report_case_files").await,
        1
    );

    let listed = app.get("/api/v1/reports", &admin).await;
    assert_eq!(listed.status, StatusCode::OK);
    assert_eq!(listed.cache_control.as_deref(), Some("no-store"));
    let shown = app.show(&admin, &reference).await;
    assert_eq!(shown.cache_control.as_deref(), Some("no-store"));
    assert_eq!(
        app.show(&admin, "2026-999999").await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.show(&admin, "contact-me").await.status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_cases_without_case_file_data(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    let mut references = Vec::new();
    for _ in 0..3 {
        references.push(app.submit_valid().await);
    }
    let acknowledged = app
        .event(&admin, &references[0], json!({ "kind": "acknowledged" }))
        .await;
    assert_eq!(acknowledged.status, StatusCode::CREATED);

    let first_page = app.get("/api/v1/reports?limit=2", &admin).await;
    let cases = first_page.body["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 2);
    assert_eq!(cases[0]["case_reference"], references[2]);
    assert_eq!(cases[1]["case_reference"], references[1]);
    let cursor = first_page.body["next_cursor"].as_str().unwrap();
    let rendered = first_page.body.to_string();
    for secret in [DESCRIPTION, TARGET_URL, CONTACT_EMAIL] {
        assert!(!rendered.contains(secret));
    }

    let second_page = app
        .get(&format!("/api/v1/reports?limit=2&cursor={cursor}"), &admin)
        .await;
    let cases = second_page.body["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0]["case_reference"], references[0]);
    assert!(second_page.body["next_cursor"].is_null());

    let filtered = app.get("/api/v1/reports?status=acknowledged", &admin).await;
    assert_eq!(filtered.body["cases"].as_array().unwrap().len(), 1);
    for query in ["status=open", "limit=0", "limit=101", "cursor=nope"] {
        let invalid = app.get(&format!("/api/v1/reports?{query}"), &admin).await;
        assert_eq!(invalid.error_code(), "invalid_query", "{query}");
    }
}

fn assert_invalid_transition(response: &ApiResponse) {
    assert_eq!(response.status, StatusCode::CONFLICT, "{}", response.body);
    assert_eq!(response.error_code(), "invalid_case_transition");
}

#[sqlx::test(migrations = "../migrations")]
async fn runs_a_case_through_its_states(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    let reference = app.submit_valid().await;
    let step = |body: Value| app.event(&admin, &reference, body);

    assert_invalid_transition(&step(json!({ "kind": "assessment" })).await);
    assert_invalid_transition(&step(json!({ "kind": "decided", "decision": "no_action" })).await);
    assert_invalid_transition(&step(json!({ "kind": "closed" })).await);
    assert_invalid_transition(&step(json!({ "kind": "reopened" })).await);

    let acknowledged = step(json!({ "kind": "acknowledged", "note": "Confirmed by hand." })).await;
    assert_eq!(
        acknowledged.status,
        StatusCode::CREATED,
        "{}",
        acknowledged.body
    );
    assert_eq!(acknowledged.body["case"]["status"], "acknowledged");
    assert!(acknowledged.body["case"]["acknowledged_at"].is_string());
    assert_eq!(acknowledged.body["event"]["note"], "Confirmed by hand.");
    assert_invalid_transition(&step(json!({ "kind": "acknowledged" })).await);

    let affected = Uuid::now_v7();
    let assessed = step(json!({
        "kind": "assessment",
        "urgency": "urgent",
        "affected": { "articles": [affected] },
    }))
    .await;
    assert_eq!(assessed.body["case"]["status"], "in_review");
    assert_eq!(assessed.body["case"]["urgency"], "urgent");
    assert_eq!(
        assessed.body["case"]["affected"]["articles"][0],
        affected.to_string()
    );
    assert!(assessed.body["case"]["assessed_at"].is_string());
    assert_invalid_transition(&step(json!({ "kind": "reporter_informed" })).await);

    let decided = step(json!({ "kind": "decided", "decision": "media_removed" })).await;
    assert_eq!(decided.body["case"]["status"], "decided");
    assert_eq!(decided.body["case"]["decision"], "media_removed");
    assert!(decided.body["case"]["decided_at"].is_string());
    for kind in ["reporter_informed", "authors_informed"] {
        assert_eq!(
            step(json!({ "kind": kind })).await.status,
            StatusCode::CREATED
        );
    }
    assert_invalid_transition(&step(json!({ "kind": "assessment" })).await);

    let closed = step(json!({ "kind": "closed" })).await;
    assert_eq!(closed.body["case"]["status"], "closed");
    assert!(closed.body["case"]["closed_at"].is_string());
    for body in [
        json!({ "kind": "acknowledged" }),
        json!({ "kind": "urgency_set", "urgency": "normal" }),
        json!({ "kind": "assigned", "assigned_to": "alice" }),
        json!({ "kind": "decided", "decision": "other" }),
        json!({ "kind": "closed" }),
        json!({ "kind": "reporter_informed" }),
    ] {
        assert_invalid_transition(&step(body).await);
    }
    let late_note = step(json!({ "kind": "note", "note": "Late remark." })).await;
    assert_eq!(late_note.status, StatusCode::CREATED);

    let reopened = step(json!({ "kind": "reopened", "note": "Objection received." })).await;
    assert_eq!(reopened.body["case"]["status"], "in_review");
    assert!(reopened.body["case"]["closed_at"].is_null());
    assert!(reopened.body["case"]["decided_at"].is_null());
    assert!(reopened.body["case"]["decision"].is_null());
    assert_eq!(reopened.body["case"]["urgency"], "urgent");

    let shown = app.show(&admin, &reference).await;
    let kinds: Vec<&str> = shown.body["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|event| event["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        [
            "received",
            "acknowledged",
            "assessment",
            "decided",
            "reporter_informed",
            "authors_informed",
            "closed",
            "note",
            "reopened"
        ]
    );
    assert_eq!(shown.body["events"][1]["note"], "Confirmed by hand.");
    assert_eq!(shown.body["events"][1]["actor_username"], "alice");
    assert!(shown.body["events"][0]["actor_id"].is_null());
}

#[sqlx::test(migrations = "../migrations")]
async fn validates_event_fields(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    let reference = app.submit_valid().await;
    app.event(&admin, &reference, json!({ "kind": "acknowledged" }))
        .await;

    let cases = [
        (json!({ "kind": "received" }), "kind"),
        (json!({ "kind": "case_file_deleted" }), "kind"),
        (json!({ "kind": "nonsense" }), "kind"),
        (json!({ "kind": "note", "note": " " }), "note"),
        (json!({ "kind": "note", "note": "a".repeat(5001) }), "note"),
        (json!({ "kind": "note", "note": "bad\u{202E}" }), "note"),
        (json!({ "kind": "note", "urgency": "urgent" }), "urgency"),
        (json!({ "kind": "urgency_set" }), "urgency"),
        (
            json!({ "kind": "urgency_set", "urgency": "extreme" }),
            "urgency",
        ),
        (
            json!({ "kind": "assessment", "decision": "other" }),
            "decision",
        ),
        (
            json!({ "kind": "assessment", "assigned_to": "alice" }),
            "assigned_to",
        ),
        (json!({ "kind": "assigned" }), "assigned_to"),
        (json!({ "kind": "note", "affected": {} }), "affected"),
    ];
    for (body, field) in cases {
        let response = app.event(&admin, &reference, body.clone()).await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(response.error_code(), "invalid_case_event", "{body}");
        assert_eq!(response.body["error"]["details"]["field"], field, "{body}");
    }
    let too_many: Vec<Uuid> = (0..101).map(|_| Uuid::now_v7()).collect();
    let response = app
        .event(
            &admin,
            &reference,
            json!({ "kind": "assessment", "affected": { "media": too_many } }),
        )
        .await;
    assert_eq!(response.body["error"]["details"]["field"], "affected");
    let malformed = app
        .event(&admin, &reference, json!({ "kind": "note", "unknown": 1 }))
        .await;
    assert_eq!(malformed.error_code(), "invalid_request_body");
}

#[sqlx::test(migrations = "../migrations")]
async fn assigns_cases_only_to_handlers(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    app.administrator("bob").await;
    app.register_verified("carol").await;
    let reference = app.submit_valid().await;

    let assigned = app
        .event(
            &admin,
            &reference,
            json!({ "kind": "assigned", "assigned_to": "bob" }),
        )
        .await;
    assert_eq!(assigned.status, StatusCode::CREATED, "{}", assigned.body);
    assert_eq!(assigned.body["case"]["assigned_username"], "bob");
    assert!(assigned.body["case"]["assigned_to"].is_string());

    for username in ["carol", "nobody"] {
        let response = app
            .event(
                &admin,
                &reference,
                json!({ "kind": "assigned", "assigned_to": username }),
            )
            .await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{username}");
        assert_eq!(response.error_code(), "invalid_assignee");
    }
    let shown = app.show(&admin, &reference).await;
    assert_eq!(shown.body["case"]["assigned_username"], "bob");
}

#[sqlx::test(migrations = "../migrations")]
async fn audits_views_and_changes_without_content(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    let reference = app.submit_valid().await;

    app.show(&admin, &reference).await;
    app.event(
        &admin,
        &reference,
        json!({ "kind": "acknowledged", "note": "private remark" }),
    )
    .await;
    app.change(
        Method::DELETE,
        &format!("/api/v1/reports/{reference}/case-file"),
        &admin,
        None,
    )
    .await;
    app.get("/api/v1/reports", &admin).await;

    let entries: Vec<(String, String, Value)> = sqlx::query_as(
        "SELECT action, target_type, details FROM audit_log_entries
         WHERE action LIKE 'report.%' ORDER BY id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    let actions: Vec<&str> = entries.iter().map(|entry| entry.0.as_str()).collect();
    assert_eq!(
        actions,
        [
            "report.case_viewed",
            "report.updated",
            "report.case_file_deleted"
        ]
    );
    for (_, target_type, details) in &entries {
        assert_eq!(target_type, "report_case");
        assert_eq!(details["case_reference"], reference);
        let rendered = details.to_string();
        for secret in [DESCRIPTION, TARGET_URL, CONTACT_EMAIL, "private remark"] {
            assert!(!rendered.contains(secret));
        }
    }
    assert_eq!(entries[1].2["event"], "acknowledged");
    assert_eq!(entries[1].2["status"], "acknowledged");
}

#[sqlx::test(migrations = "../migrations")]
async fn deletes_the_case_file_and_every_note(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    let reference = app.submit_valid().await;
    app.event(
        &admin,
        &reference,
        json!({ "kind": "acknowledged", "note": "first note" }),
    )
    .await;
    app.event(
        &admin,
        &reference,
        json!({ "kind": "note", "note": "second note" }),
    )
    .await;
    assert_eq!(
        count(&app.pool, "SELECT count(*) FROM report_case_notes").await,
        2
    );

    let path = format!("/api/v1/reports/{reference}/case-file");
    let deleted = app.change(Method::DELETE, &path, &admin, None).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);

    assert_eq!(
        count(&app.pool, "SELECT count(*) FROM report_case_files").await,
        0
    );
    assert_eq!(
        count(&app.pool, "SELECT count(*) FROM report_case_notes").await,
        0
    );
    let shown = app.show(&admin, &reference).await;
    assert_eq!(shown.status, StatusCode::OK);
    assert!(shown.body["case_file"].is_null());
    assert!(shown.body["case"]["case_file_deleted_at"].is_string());
    let events = shown.body["events"].as_array().unwrap();
    assert_eq!(events.last().unwrap()["kind"], "case_file_deleted");
    for event in events {
        assert!(event["note"].is_null());
    }
    assert_eq!(shown.body["case"]["status"], "acknowledged");

    let repeated = app.change(Method::DELETE, &path, &admin, None).await;
    assert_eq!(repeated.status, StatusCode::NO_CONTENT);
    assert_eq!(
        count(
            &app.pool,
            "SELECT count(*) FROM report_case_events WHERE kind = 'case_file_deleted'"
        )
        .await,
        1
    );

    let late_note = app
        .event(
            &admin,
            &reference,
            json!({ "kind": "note", "note": "after deletion" }),
        )
        .await;
    assert_eq!(late_note.status, StatusCode::CONFLICT);
    assert_eq!(late_note.error_code(), "case_file_deleted");
    let without_note = app
        .event(&admin, &reference, json!({ "kind": "assessment" }))
        .await;
    assert_eq!(without_note.status, StatusCode::CREATED);

    let unknown = app
        .change(
            Method::DELETE,
            "/api/v1/reports/2026-999999/case-file",
            &admin,
            None,
        )
        .await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_case_events_immutable(pool: PgPool) {
    let app = TestApp::new(pool);
    app.submit_valid().await;

    let update = sqlx::query("UPDATE report_case_events SET kind = 'note'")
        .execute(&app.pool)
        .await;
    let delete = sqlx::query("DELETE FROM report_case_events")
        .execute(&app.pool)
        .await;
    let truncate = sqlx::query("TRUNCATE report_case_events CASCADE")
        .execute(&app.pool)
        .await;

    for result in [update, delete, truncate] {
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("report case events are immutable")
        );
    }
    assert_eq!(
        count(&app.pool, "SELECT count(*) FROM report_case_events").await,
        1
    );
}
