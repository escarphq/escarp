// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{net::SocketAddr, num::NonZeroUsize, time::Duration};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{
        HeaderMap, Method, Request, StatusCode,
        header::{CACHE_CONTROL, CONTENT_TYPE, COOKIE, LOCATION, RETRY_AFTER, SET_COOKIE},
    },
};
use http_body_util::BodyExt;
use rhemon_api::{
    accounts::{
        EmailVerificationLimits, IdentityId, PasswordHasher, RecipientHashKey, Registration,
        confirm_email_verification, issue_email_verification, register_user,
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
const UNLIMITED_REQUESTS: u32 = 1_000;
const CSRF_HEADER: &str = "x-csrf-token";
const VALIDITY: Duration = Duration::from_secs(3600);
const MAX_WRITE_REQUEST_BYTES: usize = 8 * 1024 * 1024;
const LANGUAGE_CHANGE_LIMIT: u32 = 30;

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";
const INTRO: &str = "00000000-0000-7000-8000-000000000003";
const PARAGRAPH: &str = "00000000-0000-7000-8000-000000000004";
const WIDGET: &str = "00000000-0000-7000-8000-000000000005";
const SHAPE: &str = "00000000-0000-7000-8000-000000000006";
const MAX_CANVAS_HEIGHT: u32 = 50_000;

fn document(title: &str, body: &str) -> Value {
    json!({
        "schema": 1,
        "root": ROOT,
        "nodes": {
            ROOT: { "type": "article", "children": [HEADING, INTRO] },
            HEADING: { "type": "heading", "content": [{ "type": "text", "text": title }] },
            INTRO: {
                "type": "text",
                "blocks": [{
                    "type": "paragraph",
                    "id": PARAGRAPH,
                    "content": [{ "type": "text", "text": body }]
                }]
            }
        }
    })
}

fn free_document(compact_height: u32, wide_height: u32) -> Value {
    let mut document = document("Rhemon", "First version.");
    document["nodes"][ROOT]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(SHAPE));
    document["nodes"][SHAPE] = json!({ "type": "shape", "shape": "rectangle", "fill": "#336699" });
    document["nodes"][ROOT]["layouts"] = json!({
        "compact": { "mode": "free", "width": 320, "height": 400 },
        "wide": { "mode": "free", "width": 1000, "height": 400 }
    });
    for (breakpoint, height) in [("compact", compact_height), ("wide", wide_height)] {
        for (node, y, node_height) in [
            (HEADING, 0, 40),
            (INTRO, 50, 40),
            (SHAPE, 100, height - 100),
        ] {
            document["nodes"][node]["frames"][breakpoint] =
                json!({ "x": 0, "y": y, "width": 300, "height": node_height, "z": 0 });
        }
    }
    document
}

fn rotated_free_document(shape_top: u32) -> Value {
    let mut document = free_document(400, 400);
    document["nodes"][ROOT]["layouts"]["wide"]["width"] = json!(4000);
    document["nodes"][SHAPE]["frames"]["wide"] = json!({
        "x": 0, "y": shape_top, "width": 3000, "height": 100, "rotation": 90, "z": 0
    });
    document
}

struct Session {
    user_id: IdentityId,
    cookie: String,
    csrf_token: String,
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

    fn location(&self) -> &str {
        self.headers[LOCATION].to_str().unwrap()
    }
}

struct TestApp {
    router: Router,
    pool: PgPool,
}

impl TestApp {
    fn new(pool: PgPool) -> Self {
        Self::with_article_config(pool, &ArticleConfig::default())
    }

    fn with_article_config(pool: PgPool, articles: &ArticleConfig) -> Self {
        let sessions = SessionConfig {
            login_rate_limit_requests: UNLIMITED_REQUESTS,
            login_identifier_limit: UNLIMITED_REQUESTS,
            ..SessionConfig::default()
        };
        let router = build_router(AppState::new(
            pool.clone(),
            &RegistrationConfig::default(),
            &EmailVerificationConfig::default(),
            &sessions,
            articles,
            TrustedProxies::default(),
            None,
        ));
        Self { router, pool }
    }

    async fn send_raw(
        &self,
        method: Method,
        path: &str,
        session: Option<&Session>,
        csrf_token: Option<&str>,
        body: Option<String>,
    ) -> ApiResponse {
        let mut builder = Request::builder().method(method).uri(path);
        if let Some(session) = session {
            builder = builder.header(COOKIE, &session.cookie);
        }
        if let Some(csrf_token) = csrf_token {
            builder = builder.header(CSRF_HEADER, csrf_token);
        }
        let mut request = match body {
            Some(body) => builder
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(body))
                .unwrap(),
            None => builder.body(Body::empty()).unwrap(),
        };
        let peer = SocketAddr::new(CLIENT.parse().unwrap(), 50_000);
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

    async fn post(&self, path: &str, session: &Session, body: &Value) -> ApiResponse {
        self.send_raw(
            Method::POST,
            path,
            Some(session),
            Some(&session.csrf_token),
            Some(body.to_string()),
        )
        .await
    }

    async fn put(&self, path: &str, session: &Session, body: &Value) -> ApiResponse {
        self.send_raw(
            Method::PUT,
            path,
            Some(session),
            Some(&session.csrf_token),
            Some(body.to_string()),
        )
        .await
    }

    async fn get(&self, path: &str) -> ApiResponse {
        self.send_raw(Method::GET, path, None, None, None).await
    }

    async fn sign_in(&self, username: &str) -> Session {
        let hasher = PasswordHasher::new(NonZeroUsize::new(4).unwrap(), 16, VALIDITY);
        let registration = Registration::parse(
            username,
            None,
            &format!("{username}@example.com"),
            PASSWORD.to_owned(),
        )
        .unwrap();
        let user_id = register_user(&self.pool, &hasher, registration, VALIDITY)
            .await
            .unwrap();
        let limits = EmailVerificationLimits {
            per_recipient: UNLIMITED_REQUESTS,
            per_account: UNLIMITED_REQUESTS,
            window: VALIDITY,
        };
        let key = RecipientHashKey::from_hex(&"5e".repeat(32)).unwrap();
        let issued = issue_email_verification(&self.pool, user_id, &limits, &key, VALIDITY)
            .await
            .unwrap();
        confirm_email_verification(&self.pool, issued.token.as_str())
            .await
            .unwrap();

        let body = json!({ "identifier": username, "password": PASSWORD });
        let response = self
            .send_raw(
                Method::POST,
                "/api/v1/auth/login",
                None,
                None,
                Some(body.to_string()),
            )
            .await;
        assert_eq!(response.status, StatusCode::OK, "{}", response.body);
        let cookie = response.headers[SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();
        Session {
            user_id,
            cookie,
            csrf_token: response.body["csrf_token"].as_str().unwrap().to_owned(),
        }
    }

    async fn publish_free_revision(
        &self,
        session: &Session,
        base: &Value,
        compact_height: u32,
        wide_height: u32,
    ) -> ApiResponse {
        self.post(
            "/api/v1/articles/tall/revisions",
            session,
            &json!({
                "base_revision_id": base,
                "summary": "",
                "document": free_document(compact_height, wide_height)
            }),
        )
        .await
    }

    async fn insert_article(&self, author: IdentityId, slug: &str, document: &Value) -> Uuid {
        let article = Uuid::now_v7();
        let revision = Uuid::now_v7();
        let mut transaction = self.pool.begin().await.unwrap();
        sqlx::query(
            "INSERT INTO articles (id, slug, title, head_revision_id) VALUES ($1, $2, 'Rhemon', $3)",
        )
        .bind(article)
        .bind(slug)
        .bind(revision)
        .execute(&mut *transaction)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO article_revisions
                 (id, article_id, author_identity_id, summary, schema_version, document)
             VALUES ($1, $2, $3, '', 1, $4)",
        )
        .bind(revision)
        .bind(article)
        .bind(author)
        .bind(document)
        .execute(&mut *transaction)
        .await
        .unwrap();
        transaction.commit().await.unwrap();
        revision
    }

    async fn create_article(&self, session: &Session, slug: &str) -> ApiResponse {
        let body = json!({
            "slug": slug,
            "summary": "Create article",
            "document": document("Rhemon", "First version.")
        });
        let response = self.post("/api/v1/articles", session, &body).await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        response
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn creates_articles_authored_by_the_session_user(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let body = json!({
        "slug": "rhemon",
        "summary": "Create article",
        "document": document("Rhemon", "First version."),
        "author": { "id": john.user_id.as_uuid(), "username": "john" },
        "author_identity_id": john.user_id.as_uuid()
    });

    let response = app.post("/api/v1/articles", &jane, &body).await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.headers[CACHE_CONTROL], "no-store");
    let article_id = response.body["id"].as_str().unwrap();
    assert_eq!(
        response.location(),
        format!("/api/v1/articles/{article_id}")
    );
    assert_eq!(response.body["slug"], "rhemon");
    assert_eq!(response.body["title"], "Rhemon");
    assert_eq!(response.body["revision"]["parent_id"], Value::Null);
    assert_eq!(response.body["revision"]["summary"], "Create article");
    assert_eq!(
        response.body["revision"]["author"],
        json!({ "id": jane.user_id.as_uuid(), "username": "jane" })
    );
    assert_eq!(response.body["document"]["root"], ROOT);
    assert_eq!(response.body["document"]["sources"], json!({}));

    let fetched = app.get(response.location()).await;
    assert_eq!(fetched.status, StatusCode::OK);
    assert_eq!(fetched.body, response.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_revisions_on_the_current_head(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let created = app.create_article(&jane, "rhemon").await;
    let article_id = created.body["id"].as_str().unwrap();
    let base = created.body["revision"]["id"].clone();

    let response = app
        .post(
            "/api/v1/articles/rhemon/revisions",
            &jane,
            &json!({
                "base_revision_id": base,
                "summary": "Rename",
                "document": document("Rhemon encyclopedia", "Second version.")
            }),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.headers[CACHE_CONTROL], "no-store");
    let revision_id = response.body["revision"]["id"].as_str().unwrap();
    assert_eq!(
        response.location(),
        format!("/api/v1/articles/{article_id}/revisions/{revision_id}")
    );
    assert_eq!(response.body["id"], article_id);
    assert_eq!(response.body["title"], "Rhemon encyclopedia");
    assert_eq!(response.body["revision"]["parent_id"], base);
    assert_eq!(response.body["revision"]["author"]["username"], "jane");

    let fetched = app.get(response.location()).await;
    assert_eq!(fetched.body, response.body);
    let current = app.get(&format!("/api/v1/articles/{article_id}")).await;
    assert_eq!(current.body, response.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_stale_base_revisions_with_the_current_head(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let created = app.create_article(&jane, "rhemon").await;
    let base = created.body["revision"]["id"].clone();
    let publish = |body: &'static str| {
        json!({
            "base_revision_id": base,
            "summary": "",
            "document": document("Rhemon", body)
        })
    };
    let first = app
        .post(
            "/api/v1/articles/rhemon/revisions",
            &jane,
            &publish("First."),
        )
        .await;
    assert_eq!(first.status, StatusCode::CREATED);

    let stale = app
        .post(
            "/api/v1/articles/rhemon/revisions",
            &jane,
            &publish("Second."),
        )
        .await;

    assert_eq!(stale.status, StatusCode::CONFLICT);
    assert_eq!(stale.error_code(), "revision_conflict");
    assert_eq!(
        stale.body["error"]["details"]["head_revision_id"],
        first.body["revision"]["id"]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_taken_slugs(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    app.create_article(&jane, "rhemon").await;

    let response = app
        .post(
            "/api/v1/articles",
            &jane,
            &json!({ "slug": "rhemon", "summary": "", "document": document("Other", "Text.") }),
        )
        .await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(response.error_code(), "slug_taken");
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_a_session_and_its_csrf_token(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    app.create_article(&jane, "rhemon").await;
    let body = json!({ "slug": "other", "summary": "", "document": document("Other", "Text.") })
        .to_string();

    for path in ["/api/v1/articles", "/api/v1/articles/rhemon/revisions"] {
        let anonymous = app
            .send_raw(Method::POST, path, None, None, Some(body.clone()))
            .await;
        assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED, "{path}");
        assert_eq!(anonymous.error_code(), "unauthenticated", "{path}");

        for csrf_token in [None, Some("0".repeat(64).as_str())] {
            let forged = app
                .send_raw(
                    Method::POST,
                    path,
                    Some(&jane),
                    csrf_token,
                    Some(body.clone()),
                )
                .await;
            assert_eq!(forged.status, StatusCode::FORBIDDEN, "{path}");
            assert_eq!(forged.error_code(), "csrf_token_invalid", "{path}");
        }
    }

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM articles")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_requests_with_stable_codes(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let valid = document("Rhemon", "Text.");
    let mut blank_heading = document("Rhemon", "Text.");
    blank_heading["nodes"][HEADING]["content"] = json!([{ "type": "text", "text": "   " }]);
    let mut widget = document("Rhemon", "Text.");
    widget["nodes"][WIDGET] = json!({ "type": "poll", "question": "Useful?" });
    widget["nodes"][ROOT]["children"] = json!([HEADING, INTRO, WIDGET]);

    for (body, code, location) in [
        (
            json!({ "slug": "Rhemon", "summary": "", "document": valid }),
            "invalid_slug",
            None,
        ),
        (
            json!({ "slug": ROOT, "summary": "", "document": valid }),
            "invalid_slug",
            None,
        ),
        (
            json!({ "slug": "random", "summary": "", "document": valid }),
            "invalid_slug",
            None,
        ),
        (
            json!({ "slug": "pt-br", "summary": "", "document": valid }),
            "invalid_slug",
            None,
        ),
        (
            json!({ "slug": "rhemon", "language": "xx", "document": valid }),
            "invalid_language",
            None,
        ),
        (
            json!({ "slug": "rhemon", "language": 1, "document": valid }),
            "invalid_request_body",
            None,
        ),
        (
            json!({ "slug": "rhemon", "summary": "Line\nbreak", "document": valid }),
            "invalid_summary",
            None,
        ),
        (
            json!({ "slug": "rhemon", "document": { "schema": 1 } }),
            "invalid_document",
            None,
        ),
        (
            json!({ "slug": "rhemon", "document": blank_heading }),
            "invalid_text",
            Some(HEADING),
        ),
        (
            json!({ "slug": "rhemon", "document": widget }),
            "unknown_content",
            Some(WIDGET),
        ),
        (
            json!({ "summary": "", "document": valid }),
            "invalid_request_body",
            None,
        ),
    ] {
        let response = app.post("/api/v1/articles", &jane, &body).await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(response.error_code(), code, "{body}");
        assert_eq!(
            response.body["error"]["details"]["location"].as_str(),
            location,
            "{body}"
        );
    }

    let malformed = app
        .send_raw(
            Method::POST,
            "/api/v1/articles",
            Some(&jane),
            Some(&jane.csrf_token),
            Some("{".to_owned()),
        )
        .await;
    assert_eq!(malformed.status, StatusCode::BAD_REQUEST);
    assert_eq!(malformed.error_code(), "invalid_request_body");
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_oversized_request_bodies(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let body = json!({
        "slug": "rhemon",
        "summary": "a".repeat(MAX_WRITE_REQUEST_BYTES),
        "document": document("Rhemon", "Text.")
    });

    let response = app.post("/api/v1/articles", &jane, &body).await;

    assert_eq!(response.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(response.error_code(), "request_body_too_large");
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_revisions_of_missing_articles(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let body = json!({
        "base_revision_id": ROOT,
        "summary": "",
        "document": document("Rhemon", "Text.")
    });

    let response = app
        .post("/api/v1/articles/missing/revisions", &jane, &body)
        .await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
    assert_eq!(response.error_code(), "not_found");
}

#[sqlx::test(migrations = "../migrations")]
async fn rate_limits_writes_before_reading_the_request_body(pool: PgPool) {
    let app = TestApp::with_article_config(
        pool,
        &ArticleConfig {
            creation_limit: 1,
            publish_limit: 2,
            ..ArticleConfig::default()
        },
    );
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let created = app.create_article(&jane, "rhemon").await;
    let invalid = json!({ "slug": "other", "document": {} });
    let oversized = json!({
        "slug": "other",
        "summary": "a".repeat(MAX_WRITE_REQUEST_BYTES),
        "document": document("Rhemon", "Text.")
    });

    for body in [&invalid, &oversized] {
        let response = app.post("/api/v1/articles", &jane, body).await;
        assert_eq!(response.status, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(response.error_code(), "rate_limited");
        let retry_after: u64 = response.headers[RETRY_AFTER]
            .to_str()
            .unwrap()
            .parse()
            .unwrap();
        assert!((1..=3600).contains(&retry_after));
    }

    let revision = json!({
        "base_revision_id": created.body["revision"]["id"],
        "document": document("Rhemon", "Second version.")
    });
    let published = app
        .post("/api/v1/articles/rhemon/revisions", &jane, &revision)
        .await;
    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
    let limited = app
        .post("/api/v1/articles/rhemon/revisions", &jane, &invalid)
        .await;
    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(limited.error_code(), "rate_limited");

    let other = app.create_article(&john, "other").await;
    assert_eq!(other.status, StatusCode::CREATED, "{}", other.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn creates_articles_in_their_language(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    for (slug, language, expected) in [
        ("without", None, "und"),
        ("german", Some("de"), "de"),
        ("austrian", Some("DE-at"), "de-AT"),
        ("undetermined", Some("und"), "und"),
    ] {
        let mut body = json!({ "slug": slug, "document": document("Rhemon", "Text.") });
        if let Some(language) = language {
            body["language"] = json!(language);
        }
        let response = app.post("/api/v1/articles", &jane, &body).await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        assert_eq!(response.body["language"], expected);
    }

    let changes = app.get("/api/v1/articles/german/language-changes").await;
    assert_eq!(changes.body, json!({ "changes": [], "next_cursor": null }));
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_languages_in_revisions(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let created = app.create_article(&jane, "rhemon").await;

    for language in [json!("de"), json!("und"), Value::Null] {
        let response = app
            .post(
                "/api/v1/articles/rhemon/revisions",
                &jane,
                &json!({
                    "base_revision_id": created.body["revision"]["id"],
                    "language": language,
                    "document": document("Rhemon", "Second version.")
                }),
            )
            .await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{language}");
        assert_eq!(response.error_code(), "invalid_request_body");
    }
    let current = app.get("/api/v1/articles/rhemon").await;
    assert_eq!(current.body, created.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn changes_the_language_of_articles_of_other_accounts(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let created = app.create_article(&jane, "rhemon").await;
    let path = "/api/v1/articles/rhemon/language";
    let german = json!({ "language": "DE", "expected_language": "und" });

    for (session, csrf_token, status, code) in [
        (None, None, StatusCode::UNAUTHORIZED, "unauthenticated"),
        (
            Some(&john),
            None,
            StatusCode::FORBIDDEN,
            "csrf_token_invalid",
        ),
        (
            Some(&john),
            Some(jane.csrf_token.as_str()),
            StatusCode::FORBIDDEN,
            "csrf_token_invalid",
        ),
    ] {
        let body = Some(german.to_string());
        let rejected = app
            .send_raw(Method::PUT, path, session, csrf_token, body)
            .await;
        assert_eq!(rejected.status, status);
        assert_eq!(rejected.error_code(), code);
    }

    for _ in 0..2 {
        let changed = app.put(path, &john, &german).await;
        assert_eq!(changed.status, StatusCode::NO_CONTENT, "{}", changed.body);
        assert_eq!(changed.body, Value::Null);
    }
    let article = created.body["id"].as_str().unwrap();
    let current = app.get(&format!("/api/v1/articles/{article}")).await;
    assert_eq!(current.body["language"], "de");
    assert_eq!(current.body["revision"], created.body["revision"]);
    let changes = app
        .get(&format!("/api/v1/articles/{article}/language-changes"))
        .await;
    assert_eq!(changes.body["changes"].as_array().unwrap().len(), 1);
    assert_eq!(
        changes.body["changes"][0]["changed_by"],
        json!({ "id": john.user_id.as_uuid(), "username": "john" })
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_language_changes_with_stable_codes(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    app.create_article(&jane, "rhemon").await;
    let path = "/api/v1/articles/rhemon/language";
    app.put(
        path,
        &jane,
        &json!({ "language": "de", "expected_language": "und" }),
    )
    .await;

    for (body, code) in [
        (
            json!({ "language": "xx", "expected_language": "de" }),
            "invalid_language",
        ),
        (
            json!({ "language": "en", "expected_language": "xx" }),
            "invalid_language",
        ),
        (
            json!({ "language": "und", "expected_language": "de" }),
            "invalid_language",
        ),
        (json!({ "language": "en" }), "invalid_request_body"),
        (
            json!({ "language": null, "expected_language": "de" }),
            "invalid_request_body",
        ),
    ] {
        let rejected = app.put(path, &jane, &body).await;
        assert_eq!(rejected.status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(rejected.error_code(), code, "{body}");
    }
    let outdated = json!({ "language": "en", "expected_language": "und" });
    let conflict = app.put(path, &jane, &outdated).await;
    assert_eq!(conflict.status, StatusCode::CONFLICT);
    assert_eq!(conflict.error_code(), "language_conflict");
    assert_eq!(
        conflict.body["error"]["details"],
        json!({ "current_language": "de" })
    );
    let missing = app
        .put("/api/v1/articles/missing/language", &jane, &outdated)
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    let current = app.get("/api/v1/articles/rhemon").await;
    assert_eq!(current.body["language"], "de");
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_language_changes_per_account(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    app.create_article(&jane, "rhemon").await;
    let path = "/api/v1/articles/rhemon/language";
    let german = json!({ "language": "de", "expected_language": "und" });

    for _ in 0..LANGUAGE_CHANGE_LIMIT {
        let changed = app.put(path, &jane, &german).await;
        assert_eq!(changed.status, StatusCode::NO_CONTENT);
    }
    let limited = app.put(path, &jane, &german).await;
    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(limited.error_code(), "rate_limited");
    let retry_after: u64 = limited.headers[RETRY_AFTER]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!((1..=600).contains(&retry_after));
    let other = app.put(path, &john, &german).await;
    assert_eq!(other.status, StatusCode::NO_CONTENT);
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_the_height_of_free_layouts_when_creating_articles(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let create = |slug: &'static str, document: Value| json!({ "slug": slug, "summary": "", "document": document });

    let at_limit = app
        .post(
            "/api/v1/articles",
            &jane,
            &create("limit", free_document(MAX_CANVAS_HEIGHT, MAX_CANVAS_HEIGHT)),
        )
        .await;
    assert_eq!(at_limit.status, StatusCode::CREATED, "{}", at_limit.body);

    for (document, slug) in [
        (free_document(400, MAX_CANVAS_HEIGHT + 1), "wide"),
        (free_document(MAX_CANVAS_HEIGHT + 1, 400), "compact"),
        (rotated_free_document(48_600), "rotated"),
    ] {
        let response = app
            .post("/api/v1/articles", &jane, &create(slug, document))
            .await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{slug}");
        assert_eq!(response.error_code(), "canvas_too_tall", "{slug}");
        assert_eq!(
            response.body["error"]["details"]["location"], ROOT,
            "{slug}"
        );
    }

    let rotated_within = app
        .post(
            "/api/v1/articles",
            &jane,
            &create("rotated", rotated_free_document(48_400)),
        )
        .await;
    assert_eq!(
        rotated_within.status,
        StatusCode::CREATED,
        "{}",
        rotated_within.body
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn lets_taller_existing_articles_shrink_but_not_grow(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let existing = app
        .insert_article(jane.user_id, "tall", &free_document(60_000, 70_000))
        .await;
    let mut base = json!(existing);

    for (compact, wide) in [(60_000, 70_000), (55_000, 52_000)] {
        let response = app.publish_free_revision(&jane, &base, compact, wide).await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        base = response.body["revision"]["id"].clone();
    }

    for (compact, wide) in [(55_000, 52_001), (55_001, 52_000)] {
        let response = app.publish_free_revision(&jane, &base, compact, wide).await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{compact} {wide}");
        assert_eq!(response.error_code(), "canvas_too_tall");
        assert_eq!(response.body["error"]["details"]["location"], ROOT);
    }

    let within = app
        .publish_free_revision(&jane, &base, MAX_CANVAS_HEIGHT, MAX_CANVAS_HEIGHT)
        .await;
    assert_eq!(within.status, StatusCode::CREATED, "{}", within.body);
    base = within.body["revision"]["id"].clone();

    let grown = app
        .publish_free_revision(&jane, &base, MAX_CANVAS_HEIGHT, MAX_CANVAS_HEIGHT + 1)
        .await;
    assert_eq!(grown.status, StatusCode::BAD_REQUEST, "{}", grown.body);
    assert_eq!(grown.error_code(), "canvas_too_tall");
}
