// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{
    net::SocketAddr,
    num::{NonZeroU64, NonZeroUsize},
    sync::Arc,
    time::Duration,
};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{
        HeaderMap, Method, Request, StatusCode,
        header::{CACHE_CONTROL, CONTENT_TYPE, COOKIE, SET_COOKIE},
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
    document_reads::DocumentReads,
    permissions::grant_administrator,
    redactions::RedactionRegister,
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
const SINGLE_READ_MEMORY_BYTES: u64 = 128 * 1024;
const SECRET: &str = "Secret sentence about a private person.";

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";
const INTRO: &str = "00000000-0000-7000-8000-000000000003";
const PARAGRAPH: &str = "00000000-0000-7000-8000-000000000004";
const FIGURE: &str = "00000000-0000-7000-8000-000000000005";
const FRESH_BLOCK: &str = "00000000-0000-7000-8000-0000000000cc";

fn document(title: &str, body: &str) -> Value {
    document_with_block(title, body, PARAGRAPH)
}

fn document_with_block(title: &str, body: &str, block: &str) -> Value {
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
                    "id": block,
                    "content": [{ "type": "text", "text": body }]
                }]
            }
        }
    })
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
}

fn confirm_licence(path: &str, body: &Value) -> Value {
    let publishes = path == "/api/v1/articles"
        || path.ends_with("/revisions")
        || path.ends_with("/restore")
        || path.ends_with("/revert")
        || path.ends_with("/publish");
    let mut body = body.clone();
    if publishes && body.is_object() && body.get("licence").is_none() {
        body["licence"] = json!({
            "key": rhemon_api::licences::CURRENT_LICENCE_KEY,
            "terms_version": rhemon_api::licences::CURRENT_TERMS_VERSION
        });
    }
    body
}

struct TestApp {
    router: Router,
    pool: PgPool,
    _register_directory: tempfile::TempDir,
}

struct Fixture {
    admin: Session,
    article: String,
    first: String,
    second: String,
    head: String,
}

impl TestApp {
    fn new(pool: PgPool) -> Self {
        Self::with_document_reads(
            pool,
            Arc::new(DocumentReads::new(
                NonZeroU64::new(SINGLE_READ_MEMORY_BYTES).unwrap(),
            )),
        )
    }

    fn with_document_reads(pool: PgPool, document_reads: Arc<DocumentReads>) -> Self {
        let sessions = SessionConfig {
            login_rate_limit_requests: UNLIMITED_REQUESTS,
            login_identifier_limit: UNLIMITED_REQUESTS,
            ..SessionConfig::default()
        };
        let register_directory = tempfile::tempdir().unwrap();
        let register = RedactionRegister::local(register_directory.path(), VALIDITY).unwrap();
        let router = build_router(
            AppState::new(
                pool.clone(),
                &RegistrationConfig::default(),
                &EmailVerificationConfig::default(),
                &sessions,
                &ArticleConfig::default(),
                TrustedProxies::default(),
                None,
            )
            .with_document_reads(document_reads)
            .with_redaction_register(Arc::new(register)),
        );
        Self {
            router,
            pool,
            _register_directory: register_directory,
        }
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        session: Option<&Session>,
        body: Option<&Value>,
    ) -> ApiResponse {
        let mut builder = Request::builder().method(method.clone()).uri(path);
        if let Some(session) = session {
            builder = builder.header(COOKIE, &session.cookie);
            if method != Method::GET {
                builder = builder.header(CSRF_HEADER, &session.csrf_token);
            }
        }
        let mut request = match body {
            Some(body) => builder
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(confirm_licence(path, body).to_string()))
                .unwrap(),
            None => builder.body(Body::empty()).unwrap(),
        };
        request.extensions_mut().insert(ConnectInfo(SocketAddr::new(
            CLIENT.parse().unwrap(),
            50_000,
        )));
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
        let response = self
            .send(
                Method::POST,
                "/api/v1/auth/login",
                None,
                Some(&json!({ "identifier": username, "password": PASSWORD })),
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

    async fn sign_in_administrator(&self, username: &str) -> Session {
        let session = self.sign_in(username).await;
        grant_administrator(&self.pool, username).await.unwrap();
        session
    }

    async fn create_article(&self, session: &Session, slug: &str, body: &str) -> ApiResponse {
        let response = self
            .send(
                Method::POST,
                "/api/v1/articles",
                Some(session),
                Some(&json!({
                    "slug": slug,
                    "language": "en",
                    "summary": "Create article",
                    "document": document("Rhemon", body)
                })),
            )
            .await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        response
    }

    async fn publish(
        &self,
        session: &Session,
        article: &str,
        base: &str,
        document: Value,
    ) -> ApiResponse {
        self.send(
            Method::POST,
            &format!("/api/v1/articles/{article}/revisions"),
            Some(session),
            Some(&json!({ "base_revision_id": base, "summary": "Edit", "document": document })),
        )
        .await
    }

    async fn publish_text(
        &self,
        session: &Session,
        article: &str,
        base: &str,
        body: &str,
    ) -> String {
        let response = self
            .publish(session, article, base, document("Rhemon", body))
            .await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        response.body["revision"]["id"].as_str().unwrap().to_owned()
    }

    async fn fixture(&self, slug: &str) -> Fixture {
        let admin = self.sign_in_administrator(&format!("admin_{slug}")).await;
        let created = self.create_article(&admin, slug, SECRET).await;
        let article = created.body["id"].as_str().unwrap().to_owned();
        let first = created.body["revision"]["id"].as_str().unwrap().to_owned();
        let second = self
            .publish_text(&admin, &article, &first, &format!("{SECRET} Second."))
            .await;
        let head = self
            .publish_text(&admin, &article, &second, "Corrected text.")
            .await;
        Fixture {
            admin,
            article,
            first,
            second,
            head,
        }
    }

    async fn redact(&self, session: &Session, body: &Value) -> ApiResponse {
        self.send(
            Method::POST,
            "/api/v1/redactions",
            Some(session),
            Some(body),
        )
        .await
    }

    async fn dry_run_digest(&self, session: &Session, request: &Value) -> String {
        let mut dry = request.clone();
        dry["dry_run"] = json!(true);
        let response = self.redact(session, &dry).await;
        assert_eq!(response.status, StatusCode::OK, "{}", response.body);
        response.body["dry_run_digest"].as_str().unwrap().to_owned()
    }

    async fn execute(&self, session: &Session, request: &Value) -> ApiResponse {
        let digest = self.dry_run_digest(session, request).await;
        let mut body = request.clone();
        body["dry_run"] = json!(false);
        body["confirm_irreversible"] = json!(true);
        body["dry_run_digest"] = json!(digest);
        self.redact(session, &body).await
    }

    async fn stored_document(&self, revision: &str) -> Value {
        sqlx::query_scalar("SELECT document FROM article_revisions WHERE id = $1")
            .bind(Uuid::parse_str(revision).unwrap())
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn search_version(&self, article: &str) -> i64 {
        sqlx::query_scalar("SELECT search_version FROM articles WHERE id = $1")
            .bind(Uuid::parse_str(article).unwrap())
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn count(&self, table: &str) -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn head_of(&self, article: &str) -> String {
        let response = self
            .send(
                Method::GET,
                &format!("/api/v1/articles/{article}"),
                None,
                None,
            )
            .await;
        response.body["revision"]["id"].as_str().unwrap().to_owned()
    }
}

fn request(id: Uuid, article: &str, targets: &Value) -> Value {
    json!({
        "id": id,
        "category": "privacy",
        "case_reference": "T-2027-004",
        "dry_run": true,
        "subject": { "type": "article", "id": article },
        "targets": targets
    })
}

fn paragraph_targets(fixture: &Fixture) -> Value {
    json!({ "revisions": [fixture.first, fixture.second], "elements": [PARAGRAPH] })
}

fn paragraph_id(document: &Value) -> String {
    fresh_intro(document)["blocks"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn fresh_intro(document: &Value) -> &Value {
    document["nodes"]
        .as_object()
        .unwrap()
        .values()
        .find(|node| node["type"] == "text")
        .unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn previews_without_changing_anything(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("preview").await;
    let before = app.stored_document(&fixture.first).await;

    let response = app
        .redact(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &paragraph_targets(&fixture),
            ),
        )
        .await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(response.headers[CACHE_CONTROL], "no-store");
    assert_eq!(response.body["dry_run_digest"].as_str().unwrap().len(), 64);
    assert_eq!(response.body["head_not_selected_but_holds_target"], true);
    let treatments: Vec<(&str, Option<&str>)> = response.body["revisions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|revision| {
            (
                revision["id"].as_str().unwrap(),
                revision["treatment"].as_str(),
            )
        })
        .collect();
    assert_eq!(
        treatments,
        [
            (fixture.first.as_str(), Some("redacted")),
            (fixture.second.as_str(), Some("redacted")),
            (fixture.head.as_str(), Some("remapped")),
        ]
    );
    let digests = &response.body["revisions"][0]["elements"];
    assert_eq!(digests[0]["id"], PARAGRAPH);
    assert_eq!(digests[0]["digest"].as_str().unwrap().len(), 64);
    assert_ne!(
        digests[0]["digest"],
        response.body["revisions"][1]["elements"][0]["digest"]
    );
    assert_eq!(app.stored_document(&fixture.first).await, before);
    assert_eq!(app.count("redactions").await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn redacts_selected_revisions_and_remaps_the_unselected_head(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("redact").await;
    let search_before = app.search_version(&fixture.article).await;
    let head_before = app.stored_document(&fixture.head).await;
    let id = Uuid::now_v7();

    let response = app
        .execute(
            &fixture.admin,
            &request(id, &fixture.article, &paragraph_targets(&fixture)),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["affected"]["redacted_revisions"], 2);
    assert_eq!(response.body["affected"]["remapped_revisions"], 1);
    assert_eq!(response.body["register"], "written");
    for revision in [&fixture.first, &fixture.second] {
        let stored = app.stored_document(revision).await;
        let text = stored.to_string();
        assert!(!text.contains("Secret"), "{text}");
        assert!(text.contains("\"redaction\""));
        assert_ne!(paragraph_id(&stored), PARAGRAPH);
    }
    let head_after = app.stored_document(&fixture.head).await;
    assert_ne!(paragraph_id(&head_after), PARAGRAPH);
    assert_eq!(
        fresh_intro(&head_after)["blocks"][0]["content"],
        head_before["nodes"][INTRO]["blocks"][0]["content"]
    );
    assert_eq!(app.search_version(&fixture.article).await, search_before);

    let served = app
        .send(
            Method::GET,
            &format!(
                "/api/v1/articles/{}/revisions/{}",
                fixture.article, fixture.first
            ),
            None,
            None,
        )
        .await;
    assert_eq!(served.status, StatusCode::OK);
    assert!(served.body["revision"]["redacted_at"].is_string());
    assert_eq!(served.body["revision"]["summary_redacted"], false);
    let head = app
        .send(
            Method::GET,
            &format!("/api/v1/articles/{}", fixture.article),
            None,
            None,
        )
        .await;
    assert!(head.body["revision"]["redacted_at"].is_null());
}

#[sqlx::test(migrations = "../migrations")]
async fn remaps_a_head_with_very_small_and_very_large_numbers(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("numbers").await;
    let mut with_chart = document("Rhemon", "Corrected text.");
    with_chart["nodes"][FIGURE] = json!({
        "type": "chart",
        "chart": "bar",
        "title": "Measurements",
        "categories": ["small", "large"],
        "series": [{ "name": "", "values": [7.2662597461601064e-9, 123_456_789_012_345.67] }]
    });
    with_chart["nodes"][ROOT]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(FIGURE));
    let chart = with_chart["nodes"][FIGURE].clone();
    let published = app
        .publish(&fixture.admin, &fixture.article, &fixture.head, with_chart)
        .await;
    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);

    let response = app
        .execute(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &paragraph_targets(&fixture),
            ),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["affected"]["remapped_revisions"], 1);
    let head = app
        .stored_document(published.body["revision"]["id"].as_str().unwrap())
        .await;
    assert_ne!(paragraph_id(&head), PARAGRAPH);
    assert_eq!(head["nodes"][FIGURE], chart);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_older_unselected_revisions_byte_identical(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("unselected").await;
    let first_before = app.stored_document(&fixture.first).await;

    let response = app
        .execute(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &json!({ "revisions": [fixture.second], "elements": [PARAGRAPH] }),
            ),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(app.stored_document(&fixture.first).await, first_before);
    let treatment: String =
        sqlx::query_scalar("SELECT treatment FROM redaction_revisions WHERE revision_id = $1")
            .bind(Uuid::parse_str(&fixture.first).unwrap())
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(treatment, "unchanged");
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_confirmation_and_the_digest_of_the_dry_run(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("confirmation").await;
    let mut body = request(
        Uuid::now_v7(),
        &fixture.article,
        &paragraph_targets(&fixture),
    );
    body["dry_run"] = json!(false);

    let unconfirmed = app.redact(&fixture.admin, &body).await;
    assert_eq!(unconfirmed.status, StatusCode::BAD_REQUEST);
    assert_eq!(unconfirmed.error_code(), "confirmation_required");

    body["confirm_irreversible"] = json!(true);
    body["dry_run_digest"] = json!("0".repeat(64));
    let wrong = app.redact(&fixture.admin, &body).await;
    assert_eq!(wrong.status, StatusCode::CONFLICT);
    assert_eq!(wrong.error_code(), "redaction_changed");

    let digest = app.dry_run_digest(&fixture.admin, &body).await;
    app.publish_text(
        &fixture.admin,
        &fixture.article,
        &fixture.head,
        "Another edit.",
    )
    .await;
    body["dry_run_digest"] = json!(digest);
    let stale = app.redact(&fixture.admin, &body).await;
    assert_eq!(stale.error_code(), "redaction_changed");
    assert_eq!(app.count("redactions").await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn answers_repeated_requests_with_the_stored_result(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("idempotent").await;
    let id = Uuid::now_v7();
    let body = request(id, &fixture.article, &paragraph_targets(&fixture));
    let first = app.execute(&fixture.admin, &body).await;
    assert_eq!(first.status, StatusCode::CREATED);

    let mut repeated = body.clone();
    repeated["dry_run"] = json!(false);
    repeated["confirm_irreversible"] = json!(true);
    repeated["dry_run_digest"] = json!("1".repeat(64));
    let replay = app.redact(&fixture.admin, &repeated).await;
    assert_eq!(replay.status, StatusCode::OK, "{}", replay.body);
    assert_eq!(replay.body["affected"], first.body["affected"]);

    repeated["category"] = json!("copyright");
    let conflict = app.redact(&fixture.admin, &repeated).await;
    assert_eq!(conflict.status, StatusCode::CONFLICT);
    assert_eq!(conflict.error_code(), "redaction_id_conflict");
    assert_eq!(app.count("redactions").await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_stale_content_without_naming_identifiers(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("stale").await;
    let response = app
        .execute(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &paragraph_targets(&fixture),
            ),
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED);
    let head = app.head_of(&fixture.article).await;

    let stale = app
        .publish(
            &fixture.admin,
            &fixture.article,
            &head,
            document("Rhemon", SECRET),
        )
        .await;
    assert_eq!(stale.status, StatusCode::CONFLICT);
    assert_eq!(stale.error_code(), "redacted_content");
    assert!(stale.body["error"].get("details").is_none());
    assert!(!stale.body.to_string().contains(PARAGRAPH));

    let mut with_unknown = document("Rhemon", SECRET);
    with_unknown["nodes"]["00000000-0000-7000-8000-0000000000aa"] =
        json!({ "type": "poll", "question": "Which?" });
    with_unknown["nodes"][ROOT]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!("00000000-0000-7000-8000-0000000000aa"));
    let unknown = app
        .publish(&fixture.admin, &fixture.article, &head, with_unknown)
        .await;
    assert_eq!(unknown.error_code(), "redacted_content");

    let planted = app
        .publish(
            &fixture.admin,
            &fixture.article,
            &head,
            document_with_block("Rhemon", PARAGRAPH, FRESH_BLOCK),
        )
        .await;
    assert_eq!(planted.status, StatusCode::CREATED, "{}", planted.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_markers_that_no_redaction_created(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("markers").await;
    let mut with_marker = document("Rhemon", "Text.");
    with_marker["nodes"]["00000000-0000-7000-8000-0000000000bb"] = json!({ "type": "redacted" });
    with_marker["nodes"][ROOT]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!("00000000-0000-7000-8000-0000000000bb"));

    let rejected = app
        .publish(&fixture.admin, &fixture.article, &fixture.head, with_marker)
        .await;

    assert_eq!(rejected.status, StatusCode::BAD_REQUEST);
    assert_eq!(rejected.error_code(), "invalid_redaction_marker");
}

#[sqlx::test(migrations = "../migrations")]
async fn excludes_the_head_from_all_and_remaps_it(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("all").await;

    let response = app
        .execute(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &json!({ "revisions": "all", "elements": [HEADING] }),
            ),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["affected"]["redacted_revisions"], 2);
    assert_eq!(response.body["affected"]["remapped_revisions"], 1);
    let head = app.stored_document(&fixture.head).await;
    assert!(head["nodes"].get(HEADING).is_none());
    assert!(head.to_string().contains("Rhemon"));
    let older = app.stored_document(&fixture.first).await;
    assert!(!older.to_string().contains("Rhemon"));

    let article = app
        .send(
            Method::GET,
            &format!("/api/v1/articles/{}", fixture.article),
            None,
            None,
        )
        .await;
    assert_eq!(article.body["title"], "Rhemon");
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_an_edit_before_the_head_title_is_redacted(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("title").await;

    let response = app
        .redact(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &json!({ "revisions": [fixture.head], "elements": [HEADING] }),
            ),
        )
        .await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(response.error_code(), "redaction_requires_edit");
}

#[sqlx::test(migrations = "../migrations")]
async fn reports_missing_targets_and_oversized_requests(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("limits").await;
    let unknown = Uuid::now_v7().to_string();

    let missing = app
        .redact(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &json!({ "revisions": [fixture.first], "elements": [unknown] }),
            ),
        )
        .await;
    assert_eq!(missing.error_code(), "redaction_target_not_found");

    let elements: Vec<String> = (0..101).map(|_| Uuid::now_v7().to_string()).collect();
    let large = app
        .redact(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &json!({ "revisions": "all", "elements": elements }),
            ),
        )
        .await;
    assert_eq!(large.status, StatusCode::BAD_REQUEST);
    assert_eq!(large.error_code(), "redaction_too_large");

    let mut invalid = request(
        Uuid::now_v7(),
        &fixture.article,
        &paragraph_targets(&fixture),
    );
    invalid["case_reference"] = json!("Mrs. Smith");
    let rejected = app.redact(&fixture.admin, &invalid).await;
    assert_eq!(rejected.error_code(), "invalid_redaction");
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_the_permission(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("permission").await;
    let author = app.sign_in("plain_author").await;
    let body = request(
        Uuid::now_v7(),
        &fixture.article,
        &paragraph_targets(&fixture),
    );

    let denied = app.redact(&author, &body).await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    assert_eq!(denied.error_code(), "permission_denied");
    let anonymous = app
        .send(Method::POST, "/api/v1/redactions", None, Some(&body))
        .await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    let listing = app
        .send(Method::GET, "/api/v1/redactions", Some(&author), None)
        .await;
    assert_eq!(listing.status, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrations = "../migrations")]
async fn records_content_free_audit_entries_and_lists_redactions(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("auditing").await;
    let id = Uuid::now_v7();
    let created = app
        .execute(
            &fixture.admin,
            &request(id, &fixture.article, &paragraph_targets(&fixture)),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED);

    let details: Value = sqlx::query_scalar(
        "SELECT details FROM audit_log_entries WHERE action = 'content.redacted'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(details["category"], "privacy");
    assert_eq!(details["case_reference"], "T-2027-004");
    assert_eq!(details["confirm_irreversible"], true);
    let text = details.to_string();
    assert!(!text.contains("Secret"));
    assert!(!text.contains("auditing"));
    for table in ["redactions", "redaction_revisions", "redacted_elements"] {
        let rows: String = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT coalesce(string_agg(row_to_json({table})::text, ' '), '') FROM {table}"
        )))
        .fetch_one(&app.pool)
        .await
        .unwrap();
        assert!(!rows.contains("Secret"));
        assert!(!rows.contains("auditing"));
    }

    let listing = app
        .send(
            Method::GET,
            "/api/v1/redactions",
            Some(&fixture.admin),
            None,
        )
        .await;
    assert_eq!(listing.status, StatusCode::OK);
    assert_eq!(listing.headers[CACHE_CONTROL], "no-store");
    let entry = &listing.body["redactions"][0];
    assert_eq!(entry["id"], id.to_string());
    assert_eq!(entry["register"], "written");
    assert_eq!(entry["affected"]["redacted_revisions"], 2);
}

#[sqlx::test(migrations = "../migrations")]
async fn advances_the_search_version_when_the_head_is_redacted(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("search").await;
    let before = app.search_version(&fixture.article).await;

    let response = app
        .execute(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &json!({ "revisions": [fixture.head], "elements": [PARAGRAPH] }),
            ),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert!(app.search_version(&fixture.article).await > before);
    let head = app
        .send(
            Method::GET,
            &format!("/api/v1/articles/{}", fixture.article),
            None,
            None,
        )
        .await;
    assert!(head.body["revision"]["redacted_at"].is_string());
}

#[sqlx::test(migrations = "../migrations")]
async fn redacts_summaries_of_chosen_revisions(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("summaries").await;

    let response = app
        .execute(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &json!({ "summaries": [fixture.second] }),
            ),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let revision = app
        .send(
            Method::GET,
            &format!(
                "/api/v1/articles/{}/revisions/{}",
                fixture.article, fixture.second
            ),
            None,
            None,
        )
        .await;
    assert_eq!(revision.body["revision"]["summary"], "");
    assert_eq!(revision.body["revision"]["summary_redacted"], true);
    assert!(revision.body["revision"]["redacted_at"].is_string());
}

#[sqlx::test(migrations = "../migrations")]
async fn redacts_addresses_and_their_reasons(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("addresses").await;
    let created = app.create_article(&admin, "old-name", "Text.").await;
    let article = created.body["id"].as_str().unwrap().to_owned();
    let renamed = app
        .send(
            Method::PUT,
            &format!("/api/v1/articles/{article}/slug"),
            Some(&admin),
            Some(&json!({
                "slug": "new-name",
                "expected_slug": "old-name",
                "expected_language": "en",
                "reason": "Better name for the subject"
            })),
        )
        .await;
    assert_eq!(renamed.status, StatusCode::NO_CONTENT, "{}", renamed.body);
    let history = app
        .send(
            Method::GET,
            &format!("/api/v1/articles/{article}/address-changes"),
            None,
            None,
        )
        .await;
    let old_address = history.body["changes"][0]["previous_address_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let new_address = history.body["changes"][0]["address_id"]
        .as_str()
        .unwrap()
        .to_owned();

    let current = app
        .redact(
            &admin,
            &request(
                Uuid::now_v7(),
                &article,
                &json!({ "addresses": [new_address] }),
            ),
        )
        .await;
    assert_eq!(current.error_code(), "redaction_requires_edit");

    let response = app
        .execute(
            &admin,
            &request(
                Uuid::now_v7(),
                &article,
                &json!({ "addresses": [old_address] }),
            ),
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["affected"]["addresses"], 1);
    assert_eq!(response.body["affected"]["address_change_reasons"], 1);

    let gone = app
        .send(Method::GET, "/api/v1/articles/en:old-name", None, None)
        .await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
    let reachable = app
        .send(Method::GET, "/api/v1/articles/en:new-name", None, None)
        .await;
    assert_eq!(reachable.status, StatusCode::OK);
    let history = app
        .send(
            Method::GET,
            &format!("/api/v1/articles/{article}/address-changes"),
            None,
            None,
        )
        .await;
    let change = &history.body["changes"][0];
    assert!(change["previous_slug"].is_null());
    assert!(change["reason"].is_null());
    assert_eq!(change["reason_redacted"], true);
    assert_eq!(change["previous_address_id"], old_address);
    let combined = app
        .send(
            Method::GET,
            &format!("/api/v1/articles/{article}/language-address-changes"),
            None,
            None,
        )
        .await;
    assert!(!combined.body.to_string().contains("old-name"));

    let back = app
        .send(
            Method::PUT,
            &format!("/api/v1/articles/{article}/slug"),
            Some(&admin),
            Some(&json!({
                "slug": "old-name",
                "expected_slug": "new-name",
                "expected_language": "en",
                "reason": "Back again"
            })),
        )
        .await;
    assert_eq!(back.status, StatusCode::CONFLICT);
    assert_eq!(back.error_code(), "slug_taken");
}

#[sqlx::test(migrations = "../migrations")]
async fn restores_older_revisions_along_the_stored_mapping(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("restore").await;
    let response = app
        .execute(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &json!({ "revisions": [fixture.second], "elements": [PARAGRAPH] }),
            ),
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let base = app.head_of(&fixture.article).await;

    let restored = app
        .send(
            Method::POST,
            &format!(
                "/api/v1/articles/{}/revisions/{}/restore",
                fixture.article, fixture.first
            ),
            Some(&fixture.admin),
            Some(&json!({ "base_revision_id": base })),
        )
        .await;

    assert_eq!(restored.status, StatusCode::CREATED, "{}", restored.body);
    assert_ne!(paragraph_id(&restored.body["document"]), PARAGRAPH);

    let base = restored.body["revision"]["id"].as_str().unwrap().to_owned();
    let marked = app
        .send(
            Method::POST,
            &format!(
                "/api/v1/articles/{}/revisions/{}/restore",
                fixture.article, fixture.second
            ),
            Some(&fixture.admin),
            Some(&json!({ "base_revision_id": base })),
        )
        .await;
    assert_eq!(marked.status, StatusCode::CREATED, "{}", marked.body);
    assert!(
        marked.body["document"]
            .to_string()
            .contains("\"redaction\"")
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn rewrites_drafts_and_reports_the_redaction_to_stale_clients(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("drafts").await;
    let created = app
        .send(
            Method::POST,
            "/api/v1/drafts",
            Some(&fixture.admin),
            Some(&json!({
                "kind": "article",
                "article_id": fixture.article,
                "base_revision_id": fixture.head,
                "document": document("Rhemon", SECRET)
            })),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let draft = created.body["draft"]["id"].as_str().unwrap().to_owned();

    let response = app
        .execute(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &paragraph_targets(&fixture),
            ),
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["affected"]["drafts"], 1);

    let stored = app
        .send(
            Method::GET,
            &format!("/api/v1/drafts/{draft}"),
            Some(&fixture.admin),
            None,
        )
        .await;
    assert_eq!(stored.status, StatusCode::OK);
    assert_eq!(stored.body["draft"]["version"], 2);
    assert!(stored.body["draft"]["redacted_at"].is_string());
    assert!(!stored.body.to_string().contains("Secret"));
    assert_ne!(paragraph_id(&stored.body["document"]), PARAGRAPH);

    let stale = app
        .send(
            Method::PUT,
            &format!("/api/v1/drafts/{draft}"),
            Some(&fixture.admin),
            Some(&json!({ "version": 1, "document": document("Rhemon", SECRET) })),
        )
        .await;
    assert_eq!(stale.status, StatusCode::CONFLICT);
    assert_eq!(stale.error_code(), "draft_conflict");
    assert_eq!(stale.body["error"]["details"]["reason"], "redaction");
    assert_eq!(stale.body["error"]["details"]["current_version"], 2);

    let current = app
        .send(
            Method::PUT,
            &format!("/api/v1/drafts/{draft}"),
            Some(&fixture.admin),
            Some(&json!({ "version": 2, "document": document("Rhemon", SECRET) })),
        )
        .await;
    assert_eq!(current.status, StatusCode::CONFLICT);
    assert_eq!(current.error_code(), "redacted_content");
}

#[sqlx::test(migrations = "../migrations")]
async fn heals_a_stored_draft_that_still_holds_retired_ids(pool: PgPool) {
    let reads = Arc::new(DocumentReads::new(
        NonZeroU64::new(SINGLE_READ_MEMORY_BYTES).unwrap(),
    ));
    let app = TestApp::with_document_reads(pool, Arc::clone(&reads));
    let fixture = app.fixture("healing").await;
    let response = app
        .execute(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &paragraph_targets(&fixture),
            ),
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED);
    let head = app.head_of(&fixture.article).await;
    let created = app
        .send(
            Method::POST,
            "/api/v1/drafts",
            Some(&fixture.admin),
            Some(&json!({
                "kind": "article",
                "article_id": fixture.article,
                "base_revision_id": head,
                "document": document_with_block("Rhemon", "Fine.", FRESH_BLOCK)
            })),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let draft = created.body["draft"]["id"].as_str().unwrap().to_owned();
    sqlx::query("UPDATE document_drafts SET document = $2 WHERE id = $1")
        .bind(Uuid::parse_str(&draft).unwrap())
        .bind(document("Rhemon", SECRET))
        .execute(&app.pool)
        .await
        .unwrap();

    let path = format!("/api/v1/drafts/{draft}");
    let update = json!({
        "version": 1,
        "document": document_with_block("Rhemon", "Again.", FRESH_BLOCK)
    });
    let held = reads.reserve(u64::MAX).await.unwrap();
    let busy = app
        .send(Method::PUT, &path, Some(&fixture.admin), Some(&update))
        .await;
    assert_eq!(busy.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(busy.error_code(), "service_busy");
    drop(held);

    let saved = app
        .send(Method::PUT, &path, Some(&fixture.admin), Some(&update))
        .await;

    assert_eq!(saved.status, StatusCode::CONFLICT);
    assert_eq!(saved.body["error"]["details"]["reason"], "redaction");
    let stored: Value = sqlx::query_scalar("SELECT document FROM document_drafts WHERE id = $1")
        .bind(Uuid::parse_str(&draft).unwrap())
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert!(!stored.to_string().contains("Secret"));
}

#[sqlx::test(migrations = "../migrations")]
async fn heals_a_stale_draft_through_chained_redactions_in_one_save(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("chained").await;
    let first = app
        .execute(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &paragraph_targets(&fixture),
            ),
        )
        .await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.body);
    let head = app.head_of(&fixture.article).await;
    let successor = paragraph_id(&app.stored_document(&head).await);
    let second = app
        .execute(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &json!({ "revisions": "all", "elements": [successor] }),
            ),
        )
        .await;
    assert_eq!(second.status, StatusCode::CREATED, "{}", second.body);
    let head = app.head_of(&fixture.article).await;
    let created = app
        .send(
            Method::POST,
            "/api/v1/drafts",
            Some(&fixture.admin),
            Some(&json!({
                "kind": "article",
                "article_id": fixture.article,
                "base_revision_id": head,
                "document": document_with_block("Rhemon", "Fine.", FRESH_BLOCK)
            })),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let draft = created.body["draft"]["id"].as_str().unwrap().to_owned();
    sqlx::query("UPDATE document_drafts SET document = $2 WHERE id = $1")
        .bind(Uuid::parse_str(&draft).unwrap())
        .bind(document("Rhemon", SECRET))
        .execute(&app.pool)
        .await
        .unwrap();
    let fresh = document_with_block("Rhemon", "Again.", FRESH_BLOCK);

    let healing = app
        .send(
            Method::PUT,
            &format!("/api/v1/drafts/{draft}"),
            Some(&fixture.admin),
            Some(&json!({ "version": 1, "document": fresh })),
        )
        .await;

    assert_eq!(healing.status, StatusCode::CONFLICT);
    assert_eq!(healing.body["error"]["details"]["reason"], "redaction");
    let current = healing.body["error"]["details"]["current_version"]
        .as_i64()
        .unwrap();
    let saved = app
        .send(
            Method::PUT,
            &format!("/api/v1/drafts/{draft}"),
            Some(&fixture.admin),
            Some(&json!({ "version": current, "document": fresh })),
        )
        .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_media_with_the_second_permission_and_queues_the_register(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("media").await;
    let media = Uuid::now_v7();
    let mut sha256 = media.as_bytes().to_vec();
    sha256.extend_from_slice(media.as_bytes());
    sqlx::query(
        "INSERT INTO media_blobs (sha256, byte_size, generation)
         VALUES ($1, 100, gen_random_uuid())",
    )
    .bind(&sha256)
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO media
             (id, owner_id, status, content_type, byte_size, sha256, width, height,
              license, released_at)
         VALUES ($1, $2, 'ready', 'image/png', 100, $3, 10, 10, 'CC0-1.0', now())",
    )
    .bind(media)
    .bind(fixture.admin.user_id.as_uuid())
    .bind(&sha256)
    .execute(&app.pool)
    .await
    .unwrap();

    let response = app
        .execute(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &json!({ "media": [media] }),
            ),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["removed_media_ids"][0], media.to_string());
    let status: String = sqlx::query_scalar("SELECT status FROM media WHERE id = $1")
        .bind(media)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(status, "removed");
    let kind: String =
        sqlx::query_scalar("SELECT kind FROM redaction_register_outbox WHERE entry_id = $1")
            .bind(media)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(kind, "media_removal");
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_open_copies_in_other_articles(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("copies").await;
    let other = app.create_article(&fixture.admin, "copy", SECRET).await;

    let response = app
        .redact(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &paragraph_targets(&fixture),
            ),
        )
        .await;

    assert_eq!(
        response.body["open_copies"]["articles"][0],
        other.body["id"]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn names_the_media_of_a_redacted_figure_without_removing_it(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("figure").await;
    let media = Uuid::now_v7();
    let mut with_figure = document("Rhemon", "Text.");
    with_figure["nodes"][FIGURE] = json!({ "type": "figure", "media": media, "alt": "An image" });
    with_figure["nodes"][ROOT]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(FIGURE));
    sqlx::query("ALTER TABLE article_revisions DISABLE TRIGGER article_revisions_immutable")
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE article_revisions SET document = $2 WHERE id = $1")
        .bind(Uuid::parse_str(&fixture.first).unwrap())
        .bind(&with_figure)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("ALTER TABLE article_revisions ENABLE TRIGGER article_revisions_immutable")
        .execute(&app.pool)
        .await
        .unwrap();

    let response = app
        .redact(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &json!({ "revisions": [fixture.first], "elements": [FIGURE] }),
            ),
        )
        .await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(response.body["media_ids"][0], media.to_string());
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_a_table_cell_and_names_the_background_of_a_removed_element(pool: PgPool) {
    const TABLE: &str = "00000000-0000-7000-8000-000000000701";
    const REDACTED_CELL: &str = "00000000-0000-7000-8000-000000000702";
    const OPEN_CELL: &str = "00000000-0000-7000-8000-000000000703";
    const FORMULA: &str = "00000000-0000-7000-8000-000000000704";
    let app = TestApp::new(pool);
    let fixture = app.fixture("elements").await;
    let media = Uuid::now_v7();
    let mut elements = document("Rhemon", "Text.");
    elements["nodes"][TABLE] = json!({
        "type": "table",
        "columns": [{}, {}],
        "rows": [{ "cells": [
            { "id": REDACTED_CELL, "content": [{ "type": "text", "text": "Classified" }] },
            { "id": OPEN_CELL, "content": [{ "type": "text", "text": "Public" }] }
        ] }]
    });
    elements["nodes"][FORMULA] = json!({
        "type": "formula",
        "tex": "x = 42",
        "style": { "background": { "image": { "media": media, "fit": "cover" } } }
    });
    let children = elements["nodes"][ROOT]["children"].as_array_mut().unwrap();
    children.extend([json!(TABLE), json!(FORMULA)]);
    sqlx::query("ALTER TABLE article_revisions DISABLE TRIGGER article_revisions_immutable")
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE article_revisions SET document = $2 WHERE id = $1")
        .bind(Uuid::parse_str(&fixture.first).unwrap())
        .bind(&elements)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("ALTER TABLE article_revisions ENABLE TRIGGER article_revisions_immutable")
        .execute(&app.pool)
        .await
        .unwrap();

    let response = app
        .execute(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &json!({ "revisions": [fixture.first], "elements": [REDACTED_CELL, FORMULA] }),
            ),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["media_ids"][0], media.to_string());
    let stored = app.stored_document(&fixture.first).await.to_string();
    for removed in [
        "Classified",
        "x = 42",
        &media.to_string(),
        REDACTED_CELL,
        FORMULA,
    ] {
        assert!(!stored.contains(removed), "{removed}");
    }
    assert!(stored.contains("Public") && stored.contains(OPEN_CELL));
}

#[sqlx::test(migrations = "../migrations")]
async fn answers_redacted_title_when_restoring_a_wholly_redacted_revision(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("whole").await;
    let response = app
        .execute(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &json!({ "revisions": [fixture.first], "elements": "all" }),
            ),
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let stored = app.stored_document(&fixture.first).await;
    assert!(!stored.to_string().contains("Secret"));
    assert!(!stored.to_string().contains("Rhemon"));
    let revision = app
        .send(
            Method::GET,
            &format!(
                "/api/v1/articles/{}/revisions/{}",
                fixture.article, fixture.first
            ),
            None,
            None,
        )
        .await;
    assert_eq!(revision.body["revision"]["summary_redacted"], true);
    assert_eq!(revision.body["title"], "");
    let base = app.head_of(&fixture.article).await;

    let restored = app
        .send(
            Method::POST,
            &format!(
                "/api/v1/articles/{}/revisions/{}/restore",
                fixture.article, fixture.first
            ),
            Some(&fixture.admin),
            Some(&json!({ "base_revision_id": base })),
        )
        .await;

    assert_eq!(restored.status, StatusCode::CONFLICT, "{}", restored.body);
    assert_eq!(restored.error_code(), "redacted_title");
}

#[sqlx::test(migrations = "../migrations")]
async fn copies_the_markers_into_translations_of_a_redacted_head(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("translation").await;
    let response = app
        .execute(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &json!({ "revisions": [fixture.head], "elements": [PARAGRAPH] }),
            ),
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let head = app
        .send(
            Method::GET,
            &format!("/api/v1/articles/{}", fixture.article),
            None,
            None,
        )
        .await;
    let source = head.body["revision"]["id"].as_str().unwrap().to_owned();
    let created = app
        .send(
            Method::POST,
            "/api/v1/drafts",
            Some(&fixture.admin),
            Some(&json!({
                "kind": "article",
                "translation_source_revision_id": source,
                "slug": "uebersetzung",
                "language": "de",
                "document": head.body["document"]
            })),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let draft = created.body["draft"]["id"].as_str().unwrap().to_owned();

    let published = app
        .send(
            Method::POST,
            &format!("/api/v1/drafts/{draft}/publish"),
            Some(&fixture.admin),
            Some(&json!({ "version": 1, "summary": "Translation" })),
        )
        .await;

    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
    let translation = published.body["id"].as_str().unwrap().to_owned();
    let copied: i64 =
        sqlx::query_scalar("SELECT count(*) FROM redaction_markers WHERE subject_id = $1")
            .bind(Uuid::parse_str(&translation).unwrap())
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert!(copied >= 1);
    let base = published.body["revision"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let again = app
        .publish(
            &fixture.admin,
            &translation,
            &base,
            published.body["document"].clone(),
        )
        .await;
    assert_eq!(again.status, StatusCode::CREATED, "{}", again.body);
}

const SECTION: &str = "00000000-0000-7000-8000-000000000006";
const SECTION_HEADING: &str = "00000000-0000-7000-8000-000000000007";
const FORGED_MARKER: &str = "00000000-0000-7000-8000-0000000000bb";
const EMPTY_DIGEST: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

impl TestApp {
    async fn rename(&self, session: &Session, article: &str, from: &str, to: &str) {
        let response = self
            .send(
                Method::PUT,
                &format!("/api/v1/articles/{article}/slug"),
                Some(session),
                Some(&json!({
                    "slug": to,
                    "expected_slug": from,
                    "expected_language": "en",
                    "reason": "Better name for the subject"
                })),
            )
            .await;
        assert_eq!(response.status, StatusCode::NO_CONTENT, "{}", response.body);
    }

    async fn address_id(&self, article: &str, language: &str, slug: &str) -> Uuid {
        sqlx::query_scalar(
            "SELECT id FROM article_addresses
             WHERE article_id = $1 AND language = $2 AND slug = $3",
        )
        .bind(Uuid::parse_str(article).unwrap())
        .bind(language)
        .bind(slug)
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }

    async fn draft_with(&self, fixture: &Fixture, base: &str, document: Value) -> String {
        let created = self
            .send(
                Method::POST,
                "/api/v1/drafts",
                Some(&fixture.admin),
                Some(&json!({
                    "kind": "article",
                    "article_id": fixture.article,
                    "base_revision_id": base,
                    "document": document
                })),
            )
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
        created.body["draft"]["id"].as_str().unwrap().to_owned()
    }

    async fn overwrite_draft(&self, draft: &str, document: &Value) {
        sqlx::query("UPDATE document_drafts SET document = $2 WHERE id = $1")
            .bind(Uuid::parse_str(draft).unwrap())
            .bind(document)
            .execute(&self.pool)
            .await
            .unwrap();
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_drafts_saveable_when_text_quotes_a_retired_id(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("quoted").await;
    let response = app
        .execute(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &paragraph_targets(&fixture),
            ),
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED);
    let head = app.head_of(&fixture.article).await;
    let quoting = document_with_block("Rhemon", PARAGRAPH, FRESH_BLOCK);
    let draft = app.draft_with(&fixture, &head, quoting.clone()).await;

    let saved = app
        .send(
            Method::PUT,
            &format!("/api/v1/drafts/{draft}"),
            Some(&fixture.admin),
            Some(&json!({ "version": 1, "document": quoting })),
        )
        .await;

    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    let version: i64 = sqlx::query_scalar("SELECT version FROM document_drafts WHERE id = $1")
        .bind(Uuid::parse_str(&draft).unwrap())
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(version, 2);
}

#[sqlx::test(migrations = "../migrations")]
async fn leaves_the_document_of_a_summary_only_revision_alone(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("summaryonly").await;
    let before = app.stored_document(&fixture.first).await;
    let request = request(
        Uuid::now_v7(),
        &fixture.article,
        &json!({ "summaries": [fixture.first] }),
    );

    let mut dry = request.clone();
    dry["dry_run"] = json!(true);
    let preview = app.redact(&fixture.admin, &dry).await;
    let first = preview.body["revisions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|revision| revision["id"] == fixture.first.as_str())
        .unwrap();
    assert_eq!(first["treatment"], "unchanged");
    assert_eq!(first["redacts_summary"], true);

    let response = app.execute(&fixture.admin, &request).await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["affected"]["redacted_revisions"], 0);
    assert_eq!(app.stored_document(&fixture.first).await, before);
    let (summary, flagged, redacted): (String, bool, bool) = sqlx::query_as(
        "SELECT summary, summary_redacted, redacted_at IS NOT NULL
         FROM article_revisions WHERE id = $1",
    )
    .bind(Uuid::parse_str(&fixture.first).unwrap())
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!((summary.as_str(), flagged, redacted), ("", true, true));
    let treatment: String =
        sqlx::query_scalar("SELECT treatment FROM redaction_revisions WHERE revision_id = $1")
            .bind(Uuid::parse_str(&fixture.first).unwrap())
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(treatment, "unchanged");
}

#[sqlx::test(migrations = "../migrations")]
async fn redacts_descendants_that_were_moved_out_of_a_targeted_section(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("moved").await;
    let created = app.create_article(&admin, "moved", "Before.").await;
    let article = created.body["id"].as_str().unwrap().to_owned();
    let first = created.body["revision"]["id"].as_str().unwrap().to_owned();

    let mut sectioned = document("Rhemon", SECRET);
    sectioned["nodes"][ROOT]["children"] = json!([HEADING, SECTION]);
    sectioned["nodes"][SECTION] =
        json!({ "type": "section", "children": [SECTION_HEADING, INTRO] });
    sectioned["nodes"][SECTION_HEADING] =
        json!({ "type": "heading", "content": [{ "type": "text", "text": "Part" }] });
    let second = app.publish(&admin, &article, &first, sectioned).await;
    assert_eq!(second.status, StatusCode::CREATED, "{}", second.body);
    let second = second.body["revision"]["id"].as_str().unwrap().to_owned();
    let third = app
        .publish_text(&admin, &article, &second, &format!("{SECRET} Moved."))
        .await;
    let head = app
        .publish_text(&admin, &article, &third, "Corrected text.")
        .await;

    let response = app
        .execute(
            &admin,
            &request(
                Uuid::now_v7(),
                &article,
                &json!({ "revisions": "all", "elements": [SECTION] }),
            ),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    for revision in [&first, &second, &third] {
        let stored = app.stored_document(revision).await;
        assert!(!stored.to_string().contains("Secret"), "{revision}");
    }
    assert!(!app.stored_document(&head).await.to_string().contains(INTRO));
}

fn nested_section(outer: usize) -> Value {
    let section = |index: usize| format!("00000000-0000-7000-8000-0000000007{index:02}");
    let heading = |index: usize| format!("00000000-0000-7000-8000-0000000008{index:02}");
    let inner = outer + 1;
    let mut value = document("Rhemon", "Public.");
    value["nodes"].as_object_mut().unwrap().remove(INTRO);
    value["nodes"][ROOT]["children"] = json!([HEADING, section(outer)]);
    value["nodes"][section(outer)] =
        json!({ "type": "section", "children": [heading(outer), section(inner)] });
    value["nodes"][section(inner)] = json!({ "type": "section", "children": [heading(inner)] });
    for index in [outer, inner] {
        value["nodes"][heading(index)] = json!({
            "type": "heading",
            "content": [{ "type": "text", "text": format!("Secret {index}") }]
        });
    }
    value
}

#[sqlx::test(migrations = "../migrations")]
async fn widens_through_a_chain_of_nested_containers_across_revisions(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("chain").await;
    let created = app.create_article(&admin, "chain", "Before.").await;
    let article = created.body["id"].as_str().unwrap().to_owned();
    let mut previous = created.body["revision"]["id"].as_str().unwrap().to_owned();
    let mut revisions = vec![previous.clone()];
    for outer in (1..=5).rev() {
        let published = app
            .publish(&admin, &article, &previous, nested_section(outer))
            .await;
        assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
        previous = published.body["revision"]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        revisions.push(previous.clone());
    }
    let head = app
        .publish_text(&admin, &article, &previous, "Corrected text.")
        .await;
    let first_section = "00000000-0000-7000-8000-000000000701";

    let response = app
        .execute(
            &admin,
            &request(
                Uuid::now_v7(),
                &article,
                &json!({ "revisions": "all", "elements": [first_section] }),
            ),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    for revision in &revisions[1..] {
        let stored = app.stored_document(revision).await;
        assert!(!stored.to_string().contains("Secret"), "{revision}");
    }
    assert!(
        !app.stored_document(&head)
            .await
            .to_string()
            .contains("Secret")
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn reports_sources_and_digests_reached_only_by_widening(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("widening").await;
    let created = app.create_article(&admin, "widening", "Before.").await;
    let article = created.body["id"].as_str().unwrap().to_owned();
    let first = created.body["revision"]["id"].as_str().unwrap().to_owned();
    let section = "00000000-0000-7000-8000-000000000a01";
    let section_heading = "00000000-0000-7000-8000-000000000a02";
    let source = "00000000-0000-7000-8000-000000000a03";
    let citation = "00000000-0000-7000-8000-000000000a04";

    let mut sectioned = document("Rhemon", "Inside.");
    sectioned["nodes"][ROOT]["children"] = json!([HEADING, section]);
    sectioned["nodes"][section] =
        json!({ "type": "section", "children": [section_heading, INTRO] });
    sectioned["nodes"][section_heading] =
        json!({ "type": "heading", "content": [{ "type": "text", "text": "Part" }] });
    let second = app.publish(&admin, &article, &first, sectioned).await;
    assert_eq!(second.status, StatusCode::CREATED, "{}", second.body);
    let second = second.body["revision"]["id"].as_str().unwrap().to_owned();

    let mut moved = document("Rhemon", "Moved.");
    moved["nodes"][INTRO]["blocks"][0]["content"] = json!([
        { "type": "text", "text": "Moved." },
        { "type": "citation", "id": citation, "sources": [source] }
    ]);
    moved["sources"] = json!({ source: { "csl": { "type": "book", "title": "Only here" } } });
    let third = app.publish(&admin, &article, &second, moved).await;
    assert_eq!(third.status, StatusCode::CREATED, "{}", third.body);
    let third = third.body["revision"]["id"].as_str().unwrap().to_owned();
    app.publish_text(&admin, &article, &third, "Corrected text.")
        .await;
    let targets = json!({ "revisions": "all", "elements": [section] });

    let preview = app
        .redact(&admin, &request(Uuid::now_v7(), &article, &targets))
        .await;

    assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
    assert_eq!(preview.body["implied_sources"], json!([source]));
    let widened = preview.body["revisions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|revision| revision["id"] == third)
        .unwrap();
    assert!(
        widened["elements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|element| element["id"] == INTRO)
    );
    let executed = app
        .execute(&admin, &request(Uuid::now_v7(), &article, &targets))
        .await;
    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    assert!(
        !app.stored_document(&third)
            .await
            .to_string()
            .contains("Only here")
    );
    let details: Value = sqlx::query_scalar(
        "SELECT details FROM audit_log_entries WHERE action = 'content.redacted'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(details["implied_sources"], 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn binds_the_digest_to_addresses_and_the_subject(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("digest").await;
    let created = app.create_article(&admin, "old-name", "Text.").await;
    let article = created.body["id"].as_str().unwrap().to_owned();
    app.rename(&admin, &article, "old-name", "new-name").await;
    let old_address = app.address_id(&article, "en", "old-name").await;
    let targets = json!({ "addresses": [old_address] });

    let digest = app
        .dry_run_digest(&admin, &request(Uuid::now_v7(), &article, &targets))
        .await;

    assert_ne!(digest, EMPTY_DIGEST);
    let mut body = request(Uuid::now_v7(), &article, &targets);
    body["dry_run"] = json!(false);
    body["confirm_irreversible"] = json!(true);
    body["dry_run_digest"] = json!(EMPTY_DIGEST);
    let rejected = app.redact(&admin, &body).await;
    assert_eq!(rejected.status, StatusCode::CONFLICT);
    assert_eq!(rejected.error_code(), "redaction_changed");
    assert_eq!(app.count("redactions").await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn orders_redaction_times_after_earlier_redactions(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("clock").await;
    sqlx::query(
        "INSERT INTO redactions
             (id, actor_id, category, case_reference, subject_type, subject_id, targets, affected,
              created_at)
         VALUES ($1, $2, 'privacy', 'T-0', 'article', $3, '{}'::jsonb, '{}'::jsonb,
                 now() + interval '1 hour')",
    )
    .bind(Uuid::now_v7())
    .bind(fixture.admin.user_id.as_uuid())
    .bind(Uuid::parse_str(&fixture.article).unwrap())
    .execute(&app.pool)
    .await
    .unwrap();
    let id = Uuid::now_v7();

    let response = app
        .execute(
            &fixture.admin,
            &request(id, &fixture.article, &paragraph_targets(&fixture)),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let later: bool = sqlx::query_scalar(
        "SELECT created_at > (SELECT created_at FROM redactions WHERE case_reference = 'T-0')
         FROM redactions WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert!(later);
}

#[sqlx::test(migrations = "../migrations")]
async fn replaces_an_unparseable_draft_even_when_the_head_media_is_unavailable(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("headmedia").await;
    let media = Uuid::now_v7();
    let mut sha256 = media.as_bytes().to_vec();
    sha256.extend_from_slice(media.as_bytes());
    sqlx::query(
        "INSERT INTO media_blobs (sha256, byte_size, generation)
         VALUES ($1, 100, gen_random_uuid())",
    )
    .bind(&sha256)
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO media
             (id, owner_id, status, content_type, byte_size, sha256, width, height,
              license, released_at, removed_at, removal_reason)
         VALUES ($1, $2, 'removed', 'image/png', 100, $3, 10, 10, 'CC0-1.0', now(), now(),
                 'privacy')",
    )
    .bind(media)
    .bind(fixture.admin.user_id.as_uuid())
    .bind(&sha256)
    .execute(&app.pool)
    .await
    .unwrap();
    let mut with_figure = document("Rhemon", "Corrected text.");
    with_figure["nodes"][FIGURE] = json!({ "type": "figure", "media": media, "alt": "An image" });
    with_figure["nodes"][ROOT]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(FIGURE));
    sqlx::query("ALTER TABLE article_revisions DISABLE TRIGGER article_revisions_immutable")
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE article_revisions SET document = $2 WHERE id = $1")
        .bind(Uuid::parse_str(&fixture.head).unwrap())
        .bind(&with_figure)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("ALTER TABLE article_revisions ENABLE TRIGGER article_revisions_immutable")
        .execute(&app.pool)
        .await
        .unwrap();
    let draft = app
        .draft_with(&fixture, &fixture.head, document("Rhemon", SECRET))
        .await;
    app.overwrite_draft(&draft, &json!({ "schema": 999, "note": PARAGRAPH }))
        .await;

    let response = app
        .execute(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &paragraph_targets(&fixture),
            ),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let stored: Value = sqlx::query_scalar("SELECT document FROM document_drafts WHERE id = $1")
        .bind(Uuid::parse_str(&draft).unwrap())
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert!(stored["nodes"].is_object());
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_only_markers_that_the_rewrite_introduced(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("forged").await;
    let draft = app
        .draft_with(&fixture, &fixture.head, document("Rhemon", "Fine."))
        .await;
    let mut forged = document("Rhemon", SECRET);
    forged["nodes"][FORGED_MARKER] = json!({ "type": "redacted" });
    forged["nodes"][ROOT]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(FORGED_MARKER));
    app.overwrite_draft(&draft, &forged).await;

    let response = app
        .execute(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &paragraph_targets(&fixture),
            ),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let listed: i64 =
        sqlx::query_scalar("SELECT count(*) FROM redaction_markers WHERE element_id = $1")
            .bind(Uuid::parse_str(FORGED_MARKER).unwrap())
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(listed, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn warns_about_other_addresses_with_the_same_slug(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("sameslug").await;
    let created = app.create_article(&admin, "foo", "Text.").await;
    let article = created.body["id"].as_str().unwrap().to_owned();
    app.rename(&admin, &article, "foo", "bar").await;
    sqlx::query(
        "INSERT INTO article_addresses (language, slug, article_id) VALUES ('de', 'foo', $1)",
    )
    .bind(Uuid::parse_str(&article).unwrap())
    .execute(&app.pool)
    .await
    .unwrap();
    let english = app.address_id(&article, "en", "foo").await;
    let german = app.address_id(&article, "de", "foo").await;

    let response = app
        .redact(
            &admin,
            &request(Uuid::now_v7(), &article, &json!({ "addresses": [english] })),
        )
        .await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(response.body["same_slug_addresses"], json!([german]));
}

impl TestApp {
    async fn get(&self, path: &str, session: Option<&Session>) -> ApiResponse {
        self.send(Method::GET, path, session, None).await
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn filters_redactions_by_case_reference(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("redactor").await;
    let mut ids = Vec::new();
    for case_reference in ["CASE-1", "CASE-2", "CASE-1"] {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO redactions
                 (id, actor_id, category, case_reference, subject_type, subject_id, targets,
                  affected)
             VALUES ($1, $2, 'privacy', $3, 'article', $4, '{}', '{}')",
        )
        .bind(id)
        .bind(admin.user_id.as_uuid())
        .bind(case_reference)
        .bind(Uuid::now_v7())
        .execute(&app.pool)
        .await
        .unwrap();
        ids.push(id.to_string());
    }

    let path = "/api/v1/redactions?case_reference=CASE-1&limit=1";
    let first = app.get(path, Some(&admin)).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    assert_eq!(first.headers[CACHE_CONTROL], "no-store");
    assert_eq!(first.body["redactions"][0]["id"], ids[2]);
    let cursor = first.body["next_before"].as_str().unwrap();
    let second = app
        .get(&format!("{path}&before={cursor}"), Some(&admin))
        .await;
    assert_eq!(second.body["redactions"][0]["id"], ids[0]);
    let unknown = app
        .get("/api/v1/redactions?case_reference=CASE", Some(&admin))
        .await;
    assert_eq!(
        unknown.body,
        json!({ "redactions": [], "next_before": null })
    );
    for query in ["case_reference=", "case_reference=a%20b"] {
        let invalid = app
            .get(&format!("/api/v1/redactions?{query}"), Some(&admin))
            .await;
        assert_eq!(invalid.status, StatusCode::BAD_REQUEST);
        assert_eq!(invalid.error_code(), "invalid_query");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn shows_the_completion_check_without_content(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("completion").await;
    let auditor = app.sign_in("auditor").await;
    let role = Uuid::now_v7();
    for statement in [
        "INSERT INTO roles (id, name) SELECT $1, 'Auditors' WHERE $2::uuid IS NOT NULL",
        "INSERT INTO role_permissions (role_id, permission)
         SELECT $1, key FROM unnest(ARRAY['audit_log.read', 'reports.manage']) AS key
         WHERE $2::uuid IS NOT NULL",
        "INSERT INTO role_assignments (role_id, identity_id) VALUES ($1, $2)",
    ] {
        sqlx::query(statement)
            .bind(role)
            .bind(auditor.user_id.as_uuid())
            .execute(&app.pool)
            .await
            .unwrap();
    }
    let id = Uuid::now_v7();
    let targets = json!({ "revisions": [fixture.first], "elements": [PARAGRAPH] });
    let created = app
        .execute(&fixture.admin, &request(id, &fixture.article, &targets))
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let renamed = paragraph_id(&app.stored_document(&fixture.head).await);
    let path = "/api/v1/redactions/cases/T-2027-004/check";

    let anonymous = app.get(path, None).await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    let denied = app.get(path, Some(&auditor)).await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    assert_eq!(denied.error_code(), "permission_denied");

    let checked = app.get(path, Some(&fixture.admin)).await;
    assert_eq!(checked.status, StatusCode::OK, "{}", checked.body);
    assert_eq!(checked.headers[CACHE_CONTROL], "no-store");
    assert_eq!(
        checked.body,
        json!({
            "case_reference": "T-2027-004",
            "article_hits": [{
                "article_id": fixture.article,
                "revision_id": fixture.second,
                "element_ids": [PARAGRAPH]
            }],
            "article_hits_truncated": false,
            "profile_hits": [],
            "renamed_hits": [{
                "article_id": fixture.article,
                "revision_id": fixture.head,
                "element_id": renamed
            }],
            "translations": [],
            "left_in_place": [
                { "redaction_id": id, "revision_id": fixture.second, "treatment": "unchanged" },
                { "redaction_id": id, "revision_id": fixture.head, "treatment": "remapped" }
            ],
            "register_entries": [{ "kind": "redaction", "id": id, "register": "written" }]
        })
    );

    let removed_media = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO audit_log_entries (id, action, target_type, target_id, details)
         VALUES ($1, 'media.removed', 'media', $2, $3)",
    )
    .bind(Uuid::now_v7())
    .bind(removed_media)
    .bind(json!({ "reason": "privacy", "case_reference": "T-2027-006" }))
    .execute(&app.pool)
    .await
    .unwrap();
    let removal_only = app
        .get(
            "/api/v1/redactions/cases/T-2027-006/check",
            Some(&fixture.admin),
        )
        .await;
    assert_eq!(removal_only.status, StatusCode::OK);
    assert_eq!(
        removal_only.body["register_entries"],
        json!([{ "kind": "media_removal", "id": removed_media, "register": "pending" }])
    );

    for unknown in ["T-2027-005", "a%20b"] {
        let response = app
            .get(
                &format!("/api/v1/redactions/cases/{unknown}/check"),
                Some(&fixture.admin),
            )
            .await;
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{unknown}");
        assert_eq!(response.headers[CACHE_CONTROL], "no-store");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn runs_only_one_completion_check_at_a_time(pool: PgPool) {
    let reads = Arc::new(DocumentReads::default());
    let app = TestApp::with_document_reads(pool, Arc::clone(&reads));
    let admin = app.sign_in_administrator("redactor").await;
    let _running = reads.begin_analysis().await.unwrap();

    let busy = app
        .get("/api/v1/redactions/cases/T-1/check", Some(&admin))
        .await;

    assert_eq!(busy.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(busy.error_code(), "service_busy");
}

const OWN_HEADING: &str = "00000000-0000-7000-8000-0000000000d1";
const OWN_INTRO: &str = "00000000-0000-7000-8000-0000000000d2";
const SHAPE: &str = "00000000-0000-7000-8000-0000000000d3";
const CONNECTOR: &str = "00000000-0000-7000-8000-0000000000d4";
const SECRET_COLOR: &str = "#5ec2e7";
const SECRET_RELATION: &str = "Secret relation to a private person.";

fn with_root_style(mut document: Value, color: &str) -> Value {
    document["nodes"][ROOT]["style"] = json!({ "background": { "color": color } });
    document
}

fn own_document() -> Value {
    json!({
        "schema": 1,
        "root": ROOT,
        "nodes": {
            ROOT: { "type": "article", "children": [OWN_HEADING, OWN_INTRO] },
            OWN_HEADING: { "type": "heading", "content": [{ "type": "text", "text": "Own" }] },
            OWN_INTRO: {
                "type": "text",
                "blocks": [{
                    "type": "paragraph",
                    "id": FRESH_BLOCK,
                    "content": [{ "type": "text", "text": "Own text." }]
                }]
            }
        }
    })
}

fn connected_document(body: Option<(&str, &str)>) -> Value {
    let (block, text) = body.unwrap_or((FRESH_BLOCK, "Own text."));
    let mut document = document_with_block("Rhemon", text, block);
    document["nodes"][ROOT]["children"] = json!([HEADING, INTRO, SHAPE, CONNECTOR]);
    document["nodes"][SHAPE] = json!({ "type": "shape", "shape": "rectangle", "fill": "#336699" });
    document["nodes"][CONNECTOR] = json!({
        "type": "connector",
        "from": { "node": INTRO },
        "to": { "node": SHAPE },
        "stroke": { "color": "#112233", "width": 2 },
        "alt": SECRET_RELATION
    });
    document
}

impl TestApp {
    async fn create_draft(
        &self,
        session: &Session,
        article: &str,
        base: &str,
        document: Value,
    ) -> String {
        let created = self
            .send(
                Method::POST,
                "/api/v1/drafts",
                Some(session),
                Some(&json!({
                    "kind": "article",
                    "article_id": article,
                    "base_revision_id": base,
                    "document": document
                })),
            )
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
        created.body["draft"]["id"].as_str().unwrap().to_owned()
    }

    async fn draft_document(&self, draft: &str) -> Value {
        sqlx::query_scalar("SELECT document FROM document_drafts WHERE id = $1")
            .bind(Uuid::parse_str(draft).unwrap())
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn store_draft_before_the_redactions(&self, draft: &str, document: Value) -> i64 {
        sqlx::query_scalar(
            "UPDATE document_drafts
             SET document = $2,
                 redacted_at = NULL,
                 redacted_version = NULL,
                 created_at = (SELECT min(created_at) FROM redactions) - interval '1 second',
                 updated_at = (SELECT min(created_at) FROM redactions) - interval '1 second'
             WHERE id = $1
             RETURNING version",
        )
        .bind(Uuid::parse_str(draft).unwrap())
        .bind(document)
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }

    async fn save_draft(
        &self,
        session: &Session,
        draft: &str,
        version: i64,
        document: Value,
    ) -> ApiResponse {
        self.send(
            Method::PUT,
            &format!("/api/v1/drafts/{draft}"),
            Some(session),
            Some(&json!({ "version": version, "document": document })),
        )
        .await
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_the_root_style_from_drafts_without_retired_elements(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("rootstyle").await;
    let styled = app
        .publish(
            &fixture.admin,
            &fixture.article,
            &fixture.head,
            with_root_style(document("Rhemon", "Styled."), SECRET_COLOR),
        )
        .await;
    assert_eq!(styled.status, StatusCode::CREATED, "{}", styled.body);
    let styled = styled.body["revision"]["id"].as_str().unwrap().to_owned();
    let head = app
        .publish_text(&fixture.admin, &fixture.article, &styled, "Corrected text.")
        .await;
    let own = with_root_style(own_document(), SECRET_COLOR);
    let draft = app
        .create_draft(&fixture.admin, &fixture.article, &head, own.clone())
        .await;

    let response = app
        .execute(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &json!({ "revisions": [styled], "elements": "all" }),
            ),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["affected"]["drafts"], 1);
    let rewritten = app.draft_document(&draft).await;
    assert!(rewritten.to_string().contains("Own text."));
    assert!(!rewritten.to_string().contains(SECRET_COLOR));

    let version = app
        .store_draft_before_the_redactions(&draft, own.clone())
        .await;
    let healing = app
        .save_draft(&fixture.admin, &draft, version, own.clone())
        .await;
    assert_eq!(healing.status, StatusCode::CONFLICT, "{}", healing.body);
    assert_eq!(healing.body["error"]["details"]["reason"], "redaction");
    let healed = app.draft_document(&draft).await;
    assert!(healed.to_string().contains("Own text."));
    assert!(!healed.to_string().contains(SECRET_COLOR));

    let current = healing.body["error"]["details"]["current_version"]
        .as_i64()
        .unwrap();
    let restyled = app.save_draft(&fixture.admin, &draft, current, own).await;
    assert_eq!(restyled.status, StatusCode::OK, "{}", restyled.body);
    assert!(
        app.draft_document(&draft)
            .await
            .to_string()
            .contains(SECRET_COLOR)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn clears_connector_descriptions_of_removed_text_that_drafts_deleted(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_connector").await;
    let created = app
        .send(
            Method::POST,
            "/api/v1/articles",
            Some(&admin),
            Some(&json!({
                "slug": "connector",
                "language": "en",
                "summary": "Create article",
                "document": connected_document(Some((PARAGRAPH, SECRET)))
            })),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let article = created.body["id"].as_str().unwrap().to_owned();
    let head = created.body["revision"]["id"].as_str().unwrap().to_owned();
    let deleted = connected_document(None);
    let draft = app
        .create_draft(&admin, &article, &head, deleted.clone())
        .await;
    let redaction = request(
        Uuid::now_v7(),
        &article,
        &json!({ "revisions": [head], "elements": [PARAGRAPH] }),
    );
    let mut dry_run = redaction.clone();
    dry_run["dry_run"] = json!(true);
    let preview = app.redact(&admin, &dry_run).await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
    assert_eq!(preview.body["connectors_to_review"], json!([CONNECTOR]));

    let response = app.execute(&admin, &redaction).await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["affected"]["drafts"], 1);
    let rewritten = app.draft_document(&draft).await;
    assert!(rewritten.to_string().contains("Own text."));
    assert_eq!(rewritten["nodes"][CONNECTOR]["type"], "connector");
    assert!(!rewritten.to_string().contains(SECRET_RELATION));

    let version = app
        .store_draft_before_the_redactions(&draft, deleted.clone())
        .await;
    let healing = app.save_draft(&admin, &draft, version, deleted).await;
    assert_eq!(healing.status, StatusCode::CONFLICT, "{}", healing.body);
    assert_eq!(healing.body["error"]["details"]["reason"], "redaction");
    let healed = app.draft_document(&draft).await;
    assert!(healed.to_string().contains("Own text."));
    assert!(!healed.to_string().contains(SECRET_RELATION));
}

#[sqlx::test(migrations = "../migrations")]
async fn saves_drafts_untouched_by_a_later_redaction_after_one_check(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("untouched").await;
    let mut own = connected_document(None);
    own["nodes"][CONNECTOR]["from"]["node"] = json!(HEADING);
    let draft = app
        .create_draft(&fixture.admin, &fixture.article, &fixture.head, own.clone())
        .await;
    let response = app
        .execute(
            &fixture.admin,
            &request(
                Uuid::now_v7(),
                &fixture.article,
                &paragraph_targets(&fixture),
            ),
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["affected"]["drafts"], 0);

    let saved = app.save_draft(&fixture.admin, &draft, 1, own).await;

    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    assert!(
        app.draft_document(&draft)
            .await
            .to_string()
            .contains(SECRET_RELATION)
    );
}

const COPIED_CONNECTOR: &str = "00000000-0000-7000-8000-0000000000d5";
const KEPT_COLOR: &str = "#2a9d8f";

#[sqlx::test(migrations = "../migrations")]
async fn clears_copied_connectors_to_content_the_head_lost(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_copied").await;
    let created = app
        .send(
            Method::POST,
            "/api/v1/articles",
            Some(&admin),
            Some(&json!({
                "slug": "copied",
                "language": "en",
                "summary": "Create article",
                "document": connected_document(Some((PARAGRAPH, SECRET)))
            })),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let article = created.body["id"].as_str().unwrap().to_owned();
    let head = created.body["revision"]["id"].as_str().unwrap().to_owned();
    let mut copied = connected_document(None);
    let connector = copied["nodes"]
        .as_object_mut()
        .unwrap()
        .remove(CONNECTOR)
        .unwrap();
    copied["nodes"][COPIED_CONNECTOR] = connector;
    copied["nodes"][ROOT]["children"] = json!([HEADING, INTRO, SHAPE, COPIED_CONNECTOR]);
    let draft = app
        .create_draft(&admin, &article, &head, copied.clone())
        .await;

    let response = app
        .execute(
            &admin,
            &request(
                Uuid::now_v7(),
                &article,
                &json!({ "revisions": [head], "elements": [PARAGRAPH] }),
            ),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["affected"]["drafts"], 1);
    let rewritten = app.draft_document(&draft).await;
    assert!(rewritten.to_string().contains("Own text."));
    assert_eq!(rewritten["nodes"][COPIED_CONNECTOR]["type"], "connector");
    assert!(!rewritten.to_string().contains(SECRET_RELATION));

    let version = app
        .store_draft_before_the_redactions(&draft, copied.clone())
        .await;
    let healing = app.save_draft(&admin, &draft, version, copied).await;
    assert_eq!(healing.status, StatusCode::CONFLICT, "{}", healing.body);
    assert_eq!(healing.body["error"]["details"]["reason"], "redaction");
    assert!(
        !app.draft_document(&draft)
            .await
            .to_string()
            .contains(SECRET_RELATION)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn counts_and_rewrites_only_drafts_whose_root_style_the_redaction_removed(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("rootcount").await;
    let styled = app
        .publish(
            &fixture.admin,
            &fixture.article,
            &fixture.head,
            with_root_style(document("Rhemon", "Styled."), SECRET_COLOR),
        )
        .await;
    assert_eq!(styled.status, StatusCode::CREATED, "{}", styled.body);
    let styled = styled.body["revision"]["id"].as_str().unwrap().to_owned();
    let kept = app
        .publish(
            &fixture.admin,
            &fixture.article,
            &styled,
            with_root_style(document("Rhemon", "Corrected text."), KEPT_COLOR),
        )
        .await;
    assert_eq!(kept.status, StatusCode::CREATED, "{}", kept.body);
    let head = kept.body["revision"]["id"].as_str().unwrap().to_owned();
    let shared = with_root_style(own_document(), KEPT_COLOR);
    let shared_draft = app
        .create_draft(&fixture.admin, &fixture.article, &head, shared)
        .await;
    let shared = app.draft_document(&shared_draft).await;
    let author = app.sign_in("rootcount_author").await;
    let removed_draft = app
        .create_draft(
            &author,
            &fixture.article,
            &head,
            with_root_style(own_document(), SECRET_COLOR),
        )
        .await;
    let redaction = request(
        Uuid::now_v7(),
        &fixture.article,
        &json!({ "revisions": [styled], "elements": "all" }),
    );
    let mut dry_run = redaction.clone();
    dry_run["dry_run"] = json!(true);
    let preview = app.redact(&fixture.admin, &dry_run).await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
    assert_eq!(preview.body["drafts"]["drafts"], 1);

    let response = app.execute(&fixture.admin, &redaction).await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["affected"]["drafts"], 1);
    assert_eq!(app.draft_document(&shared_draft).await, shared);
    let rewritten = app.draft_document(&removed_draft).await.to_string();
    assert!(rewritten.contains("Own text."));
    assert!(!rewritten.contains(SECRET_COLOR));
    assert!(!rewritten.contains(KEPT_COLOR));
}

fn with_connector_id(mut document: Value, id: &str) -> Value {
    let nodes = document["nodes"].as_object_mut().unwrap();
    let connector = nodes.remove(CONNECTOR).unwrap();
    nodes.insert(id.to_owned(), connector);
    document["nodes"][ROOT]["children"] = json!([HEADING, INTRO, SHAPE, id]);
    document
}

#[sqlx::test(migrations = "../migrations")]
async fn clears_connectors_to_text_removed_only_from_an_earlier_revision(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_earlier").await;
    for (slug, connector) in [("same", CONNECTOR), ("new", COPIED_CONNECTOR)] {
        let created = app
            .send(
                Method::POST,
                "/api/v1/articles",
                Some(&admin),
                Some(&json!({
                    "slug": slug,
                    "language": "en",
                    "summary": "Create article",
                    "document": connected_document(Some((PARAGRAPH, SECRET)))
                })),
            )
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
        let article = created.body["id"].as_str().unwrap().to_owned();
        let first = created.body["revision"]["id"].as_str().unwrap().to_owned();
        let mut corrected = connected_document(Some((PARAGRAPH, "Corrected text.")));
        corrected["nodes"]
            .as_object_mut()
            .unwrap()
            .remove(CONNECTOR);
        corrected["nodes"][ROOT]["children"] = json!([HEADING, INTRO, SHAPE]);
        let published = app.publish(&admin, &article, &first, corrected).await;
        assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
        let own = with_connector_id(connected_document(None), connector);
        let draft = app.create_draft(&admin, &article, &first, own).await;

        let response = app
            .execute(
                &admin,
                &request(
                    Uuid::now_v7(),
                    &article,
                    &json!({ "revisions": [first], "elements": [PARAGRAPH] }),
                ),
            )
            .await;

        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        assert_eq!(response.body["affected"]["drafts"], 1, "{connector}");
        let rewritten = app.draft_document(&draft).await;
        assert!(rewritten.to_string().contains("Own text."));
        assert_eq!(rewritten["nodes"][connector]["type"], "connector");
        assert!(
            !rewritten.to_string().contains(SECRET_RELATION),
            "{connector}"
        );
    }
}

const SWATCH: &str = "00000000-0000-7000-8000-0000000000e1";
const OTHER_SWATCH: &str = "00000000-0000-7000-8000-0000000000e2";
const NAME_SECRET: &str = "Layer about the private person";

fn designed_document() -> Value {
    let mut designed = document("Rhemon", "Plain text.");
    designed["sources"] = json!({});
    let nodes = &mut designed["nodes"];
    nodes[ROOT]["layouts"] = json!({
        "wide": {
            "mode": "free",
            "width": 1200,
            "height": 800,
            "columnGrid": { "count": 12, "gutter": 24, "margin": 64 }
        }
    });
    nodes[ROOT]["palette"] = json!([
        { "id": SWATCH, "color": "#1f4fd8", "name": "Accent" },
        { "id": OTHER_SWATCH, "color": "#0b0d12cc" }
    ]);
    nodes[HEADING]["frames"] =
        json!({ "wide": { "x": 40, "y": 40, "width": 600, "height": 80, "z": 1 } });
    nodes[INTRO]["frames"] =
        json!({ "wide": { "x": 40, "y": 160, "width": 600, "height": 200, "z": 2 } });
    nodes[INTRO]["name"] = json!("Introduction");
    nodes[INTRO]["locked"] = json!(true);
    designed
}

fn named_document(body: &str, name: &str) -> Value {
    let mut named = document("Rhemon", body);
    named["nodes"][INTRO]["name"] = json!(name);
    named
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_layer_metadata_and_rejects_retired_swatches(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_palette").await;
    let created = app
        .send(
            Method::POST,
            "/api/v1/articles",
            Some(&admin),
            Some(&json!({
                "slug": "palette",
                "language": "en",
                "summary": "Create article",
                "document": designed_document()
            })),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let article = created.body["id"].as_str().unwrap().to_owned();
    let head = created.body["revision"]["id"].as_str().unwrap().to_owned();
    let read = app
        .send(
            Method::GET,
            &format!("/api/v1/articles/{article}/revisions/{head}"),
            None,
            None,
        )
        .await;
    assert_eq!(created.body["document"], designed_document());
    assert_eq!(read.body["document"], designed_document());
    assert_eq!(app.stored_document(&head).await, designed_document());

    let response = app
        .execute(
            &admin,
            &request(
                Uuid::now_v7(),
                &article,
                &json!({ "revisions": [head], "elements": [SWATCH] }),
            ),
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let stored = app.stored_document(&head).await;
    assert_eq!(
        stored["nodes"][ROOT]["palette"],
        json!([{ "id": OTHER_SWATCH, "color": "#0b0d12cc" }])
    );
    assert_eq!(stored["nodes"][INTRO]["name"], "Introduction");

    let reintroduced = app
        .publish(&admin, &article, &head, designed_document())
        .await;
    assert_eq!(reintroduced.status, StatusCode::CONFLICT);
    assert_eq!(reintroduced.error_code(), "redacted_content");
    let mut renamed = designed_document();
    renamed["nodes"][ROOT]["palette"][0]["id"] = json!(FRESH_BLOCK);
    let accepted = app.publish(&admin, &article, &head, renamed).await;
    assert_eq!(accepted.status, StatusCode::CREATED, "{}", accepted.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_layer_names_from_rewritten_revisions_drafts_and_exports(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_names").await;
    let created = app
        .send(
            Method::POST,
            "/api/v1/articles",
            Some(&admin),
            Some(&json!({
                "slug": "names",
                "language": "en",
                "summary": "Create article",
                "document": named_document(SECRET, NAME_SECRET)
            })),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let article = created.body["id"].as_str().unwrap().to_owned();
    let first = created.body["revision"]["id"].as_str().unwrap().to_owned();
    let second = app
        .publish(
            &admin,
            &article,
            &first,
            named_document("Corrected text.", "Neutral label"),
        )
        .await;
    assert_eq!(second.status, StatusCode::CREATED, "{}", second.body);
    let second = second.body["revision"]["id"].as_str().unwrap().to_owned();
    app.create_draft(
        &admin,
        &article,
        &second,
        named_document("Draft text.", NAME_SECRET),
    )
    .await;
    let export = app
        .send(Method::GET, "/api/v1/account/export", Some(&admin), None)
        .await;
    assert!(export.body.to_string().contains(NAME_SECRET));

    let response = app
        .execute(
            &admin,
            &request(
                Uuid::now_v7(),
                &article,
                &json!({ "revisions": [first], "elements": [PARAGRAPH] }),
            ),
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);

    let revision = app
        .send(
            Method::GET,
            &format!("/api/v1/articles/{article}/revisions/{first}"),
            None,
            None,
        )
        .await;
    assert_eq!(revision.status, StatusCode::OK);
    assert!(
        revision.body["document"]["nodes"][INTRO]
            .get("name")
            .is_none()
    );
    let comparison = app
        .send(
            Method::GET,
            &format!("/api/v1/articles/{article}/comparison?from={first}&to={second}"),
            None,
            None,
        )
        .await;
    assert_eq!(comparison.status, StatusCode::OK, "{}", comparison.body);
    let export = app
        .send(Method::GET, "/api/v1/account/export", Some(&admin), None)
        .await;
    assert_eq!(export.status, StatusCode::OK);

    let reverted = app
        .send(
            Method::POST,
            &format!("/api/v1/articles/{article}/revisions/{second}/revert"),
            Some(&admin),
            Some(&json!({
                "base_revision_id": second,
                "changes": [format!("node:{INTRO}:presentation")]
            })),
        )
        .await;
    assert_eq!(reverted.status, StatusCode::CREATED, "{}", reverted.body);
    let head = app.head_of(&article).await;
    assert!(
        app.stored_document(&head).await["nodes"][INTRO]
            .get("name")
            .is_none()
    );
    let restored = app
        .send(
            Method::POST,
            &format!("/api/v1/articles/{article}/revisions/{first}/restore"),
            Some(&admin),
            Some(&json!({ "base_revision_id": head })),
        )
        .await;
    assert_eq!(restored.status, StatusCode::CREATED, "{}", restored.body);

    for body in [
        &revision.body,
        &comparison.body,
        &export.body,
        &reverted.body,
        &restored.body,
    ] {
        assert!(!body.to_string().contains(NAME_SECRET));
    }
}

const SECTION_NAME_SECRET: &str = "Chapter on the private person";
const KEPT_NAME: &str = "Title layer";
const DRAFT_BLOCK: &str = "00000000-0000-7000-8000-0000000000e3";
const DRAFT_TEXT: &str = "Own text of the draft.";

fn named_section_document(body: &str) -> Value {
    let mut sectioned = named_document(body, NAME_SECRET);
    let nodes = &mut sectioned["nodes"];
    nodes[ROOT]["children"] = json!([HEADING, SECTION]);
    nodes[HEADING]["name"] = json!(KEPT_NAME);
    nodes[SECTION] = json!({
        "type": "section",
        "name": SECTION_NAME_SECRET,
        "children": [SECTION_HEADING, INTRO]
    });
    nodes[SECTION_HEADING] =
        json!({ "type": "heading", "content": [{ "type": "text", "text": "History" }] });
    sectioned
}

async fn redact_named_section_with_draft(pool: PgPool, slug: &str, draft: Value) -> (Value, Value) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator(&format!("admin_{slug}")).await;
    let created = app
        .send(
            Method::POST,
            "/api/v1/articles",
            Some(&admin),
            Some(&json!({
                "slug": slug,
                "language": "en",
                "summary": "Create article",
                "document": named_section_document(SECRET)
            })),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let article = created.body["id"].as_str().unwrap().to_owned();
    let head = created.body["revision"]["id"].as_str().unwrap().to_owned();
    let draft = app.create_draft(&admin, &article, &head, draft).await;

    let response = app
        .execute(
            &admin,
            &request(
                Uuid::now_v7(),
                &article,
                &json!({ "revisions": [head], "elements": [PARAGRAPH] }),
            ),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["affected"]["drafts"], 1);
    (
        app.draft_document(&draft).await,
        app.stored_document(&head).await,
    )
}

fn assert_recorded_names_cleared(document: &Value) {
    let serialized = document.to_string();
    assert!(!serialized.contains(NAME_SECRET), "{document}");
    assert!(!serialized.contains(SECTION_NAME_SECRET), "{document}");
    assert_eq!(document["nodes"][HEADING]["name"], KEPT_NAME);
}

#[sqlx::test(migrations = "../migrations")]
async fn clears_recorded_names_in_drafts_without_the_redacted_content(pool: PgPool) {
    let mut draft = named_section_document(SECRET);
    draft["nodes"][INTRO]["blocks"] = json!([{
        "type": "paragraph",
        "id": DRAFT_BLOCK,
        "content": [{ "type": "text", "text": DRAFT_TEXT }]
    }]);

    let (rewritten, head) = redact_named_section_with_draft(pool, "unheld", draft).await;

    assert_recorded_names_cleared(&head);
    assert_recorded_names_cleared(&rewritten);
    assert!(rewritten.to_string().contains(DRAFT_TEXT));
}

#[sqlx::test(migrations = "../migrations")]
async fn clears_recorded_names_in_drafts_that_moved_the_redacted_content(pool: PgPool) {
    let mut draft = named_section_document(SECRET);
    draft["nodes"][ROOT]["children"] = json!([HEADING, SECTION, INTRO]);
    draft["nodes"][SECTION]["children"] = json!([SECTION_HEADING]);

    let (rewritten, head) = redact_named_section_with_draft(pool, "moved", draft).await;

    assert_recorded_names_cleared(&head);
    assert_recorded_names_cleared(&rewritten);
    assert_eq!(
        rewritten["nodes"][ROOT]["children"],
        json!([HEADING, SECTION, INTRO])
    );
    assert!(!rewritten.to_string().contains(SECRET));
}

const THIRD_SWATCH: &str = "00000000-0000-7000-8000-0000000000e4";
const DRAFT_SWATCH: &str = "00000000-0000-7000-8000-0000000000e5";
const THIRD_COLOR: &str = "#264653";
const GRID_SECRET: &str = "Grid note about the private person";

fn laid_out(mut document: Value, palette: Value, grid: Value) -> Value {
    let root = document["root"].as_str().unwrap().to_owned();
    let children: Vec<String> = document["nodes"][&root]["children"]
        .as_array()
        .unwrap()
        .iter()
        .map(|child| child.as_str().unwrap().to_owned())
        .collect();
    for (index, child) in children.iter().enumerate() {
        document["nodes"][child]["frames"] = json!({
            "wide": { "x": 40, "y": 40 + 160 * index, "width": 600, "height": 120, "z": index + 1 }
        });
    }
    let nodes = &mut document["nodes"];
    nodes[&root]["layouts"] = json!({
        "wide": { "mode": "free", "width": 1200, "height": 800, "columnGrid": grid }
    });
    nodes[&root]["palette"] = palette;
    document
}

fn kept_palette() -> Value {
    json!([
        { "id": OTHER_SWATCH, "color": KEPT_COLOR },
        { "id": THIRD_SWATCH, "color": THIRD_COLOR }
    ])
}

#[sqlx::test(migrations = "../migrations")]
async fn counts_only_drafts_whose_swatches_or_grid_fields_the_head_lacks(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("palettecount").await;
    let mut styled = document("Rhemon", "Styled.");
    styled["nodes"][ROOT]["palette"] = json!([{ "id": SWATCH, "color": SECRET_COLOR }]);
    let styled = app
        .publish(&fixture.admin, &fixture.article, &fixture.head, styled)
        .await;
    assert_eq!(styled.status, StatusCode::CREATED, "{}", styled.body);
    let styled = styled.body["revision"]["id"].as_str().unwrap().to_owned();
    let kept = app
        .publish(
            &fixture.admin,
            &fixture.article,
            &styled,
            laid_out(
                document("Rhemon", "Corrected text."),
                kept_palette(),
                json!({ "count": 12 }),
            ),
        )
        .await;
    assert_eq!(kept.status, StatusCode::CREATED, "{}", kept.body);
    let head = kept.body["revision"]["id"].as_str().unwrap().to_owned();
    let shared_draft = app
        .create_draft(
            &fixture.admin,
            &fixture.article,
            &head,
            laid_out(
                own_document(),
                json!([{ "id": THIRD_SWATCH, "color": THIRD_COLOR }]),
                json!({ "count": 6, "gutter": 16 }),
            ),
        )
        .await;
    let shared = app.draft_document(&shared_draft).await;
    let swatch_author = app.sign_in("palettecount_swatch").await;
    let swatch_draft = app
        .create_draft(
            &swatch_author,
            &fixture.article,
            &head,
            laid_out(
                own_document(),
                json!([{ "id": DRAFT_SWATCH, "color": SECRET_COLOR }]),
                json!({ "count": 12 }),
            ),
        )
        .await;
    let grid_author = app.sign_in("palettecount_grid").await;
    let grid_draft = app
        .create_draft(
            &grid_author,
            &fixture.article,
            &head,
            laid_out(
                own_document(),
                kept_palette(),
                json!({ "count": 12, "note": GRID_SECRET }),
            ),
        )
        .await;
    let redaction = request(
        Uuid::now_v7(),
        &fixture.article,
        &json!({ "revisions": [styled], "elements": "all" }),
    );
    let mut dry_run = redaction.clone();
    dry_run["dry_run"] = json!(true);
    let preview = app.redact(&fixture.admin, &dry_run).await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
    assert_eq!(preview.body["drafts"]["drafts"], 2);

    let response = app.execute(&fixture.admin, &redaction).await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["affected"]["drafts"], 2);
    assert_eq!(app.draft_document(&shared_draft).await, shared);
    let swatch = app.draft_document(&swatch_draft).await;
    assert!(swatch.to_string().contains("Own text."));
    assert!(!swatch.to_string().contains(SECRET_COLOR), "{swatch}");
    let grid = app.draft_document(&grid_draft).await;
    assert!(grid.to_string().contains("Own text."));
    assert!(!grid.to_string().contains(GRID_SECRET), "{grid}");
    assert_eq!(grid["nodes"][ROOT]["palette"], kept_palette());
}

const HEADING_NAME_SECRET: &str = "Heading about the private person";

#[sqlx::test(migrations = "../migrations")]
async fn clears_names_of_headings_the_head_no_longer_holds_in_drafts(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_lost_heading").await;
    let mut sectioned = named_section_document(SECRET);
    sectioned["nodes"][SECTION_HEADING]["name"] = json!(HEADING_NAME_SECRET);
    let created = app
        .send(
            Method::POST,
            "/api/v1/articles",
            Some(&admin),
            Some(&json!({
                "slug": "lost-heading",
                "language": "en",
                "summary": "Create article",
                "document": sectioned
            })),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let article = created.body["id"].as_str().unwrap().to_owned();
    let first = created.body["revision"]["id"].as_str().unwrap().to_owned();
    let published = app
        .publish(
            &admin,
            &article,
            &first,
            document("Rhemon", "Corrected text."),
        )
        .await;
    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
    let draft = app.create_draft(&admin, &article, &first, sectioned).await;

    let response = app
        .execute(
            &admin,
            &request(
                Uuid::now_v7(),
                &article,
                &json!({ "revisions": [first], "elements": [SECTION_HEADING] }),
            ),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["affected"]["drafts"], 1);
    let rewritten = app.draft_document(&draft).await.to_string();
    assert!(!rewritten.contains(HEADING_NAME_SECRET), "{rewritten}");
    assert!(!rewritten.contains(SECTION_NAME_SECRET), "{rewritten}");
    let stored = app.stored_document(&first).await.to_string();
    assert!(!stored.contains(HEADING_NAME_SECRET), "{stored}");
}

const PRESET: &str = "00000000-0000-7000-8000-0000000000e6";
const OTHER_PRESET: &str = "00000000-0000-7000-8000-0000000000e7";
const DRAFT_PRESET: &str = "00000000-0000-7000-8000-0000000000e8";
const THIRD_PRESET: &str = "00000000-0000-7000-8000-0000000000e9";
const PRESET_SECRET: &str = "Style named after the private person";

fn preset_style() -> Value {
    json!({ "typography": { "font": "serif", "size": 28 }, "padding": 16 })
}

fn kept_presets() -> Value {
    json!([{ "id": OTHER_PRESET, "name": "Card", "style": { "radius": 8 } }])
}

fn with_style_presets(mut document: Value, presets: Value, hinted: &str, preset: &str) -> Value {
    let nodes = &mut document["nodes"];
    nodes[ROOT]["stylePresets"] = presets;
    nodes[hinted]["style"] = preset_style();
    nodes[hinted]["stylePreset"] = json!(preset);
    document
}

fn preset_document() -> Value {
    let mut presets = kept_presets();
    presets.as_array_mut().unwrap().insert(
        0,
        json!({ "id": PRESET, "name": PRESET_SECRET, "style": preset_style() }),
    );
    let mut styled = with_style_presets(document("Rhemon", "Plain text."), presets, INTRO, PRESET);
    styled["sources"] = json!({});
    styled
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_targeted_style_presets_and_rejects_their_ids(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_presets").await;
    let created = app
        .send(
            Method::POST,
            "/api/v1/articles",
            Some(&admin),
            Some(&json!({
                "slug": "presets",
                "language": "en",
                "summary": "Create article",
                "document": preset_document()
            })),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    assert_eq!(created.body["document"], preset_document());
    let article = created.body["id"].as_str().unwrap().to_owned();
    let head = created.body["revision"]["id"].as_str().unwrap().to_owned();
    let draft = app
        .create_draft(&admin, &article, &head, preset_document())
        .await;

    let response = app
        .execute(
            &admin,
            &request(
                Uuid::now_v7(),
                &article,
                &json!({ "revisions": [head], "elements": [PRESET] }),
            ),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["affected"]["drafts"], 1);
    let stored = app.stored_document(&head).await;
    assert_eq!(stored["nodes"][ROOT]["stylePresets"], kept_presets());
    assert_eq!(stored["nodes"][INTRO]["style"], preset_style());
    assert!(stored["nodes"][INTRO].get("stylePreset").is_none());
    assert_eq!(app.draft_document(&draft).await, stored);
    let reintroduced = app
        .publish(&admin, &article, &head, preset_document())
        .await;
    assert_eq!(reintroduced.status, StatusCode::CONFLICT);
    assert_eq!(reintroduced.error_code(), "redacted_content");
    let renamed = with_style_presets(
        document("Rhemon", "Plain text."),
        json!([{ "id": FRESH_BLOCK, "name": "Pull quote", "style": preset_style() }]),
        INTRO,
        FRESH_BLOCK,
    );
    let accepted = app.publish(&admin, &article, &head, renamed).await;
    assert_eq!(accepted.status, StatusCode::CREATED, "{}", accepted.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn counts_only_drafts_whose_style_presets_the_head_lacks(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("presetcount").await;
    let styled = with_style_presets(
        document("Rhemon", "Styled."),
        json!([{ "id": PRESET, "name": PRESET_SECRET, "style": preset_style() }]),
        INTRO,
        PRESET,
    );
    let styled = app
        .publish(&fixture.admin, &fixture.article, &fixture.head, styled)
        .await;
    assert_eq!(styled.status, StatusCode::CREATED, "{}", styled.body);
    let styled = styled.body["revision"]["id"].as_str().unwrap().to_owned();
    let mut head_presets = kept_presets();
    head_presets
        .as_array_mut()
        .unwrap()
        .push(json!({ "id": THIRD_PRESET, "name": "Quote", "style": preset_style() }));
    let kept = with_style_presets(
        document("Rhemon", "Corrected text."),
        head_presets,
        INTRO,
        OTHER_PRESET,
    );
    let kept = app
        .publish(&fixture.admin, &fixture.article, &styled, kept)
        .await;
    assert_eq!(kept.status, StatusCode::CREATED, "{}", kept.body);
    let head = kept.body["revision"]["id"].as_str().unwrap().to_owned();
    let shared_draft = app
        .create_draft(
            &fixture.admin,
            &fixture.article,
            &head,
            with_style_presets(own_document(), kept_presets(), OWN_INTRO, OTHER_PRESET),
        )
        .await;
    let shared = app.draft_document(&shared_draft).await;
    let preset_author = app.sign_in("presetcount_own").await;
    let preset_draft = app
        .create_draft(
            &preset_author,
            &fixture.article,
            &head,
            with_style_presets(
                own_document(),
                json!([{ "id": DRAFT_PRESET, "name": PRESET_SECRET, "style": preset_style() }]),
                OWN_INTRO,
                DRAFT_PRESET,
            ),
        )
        .await;
    let redaction = request(
        Uuid::now_v7(),
        &fixture.article,
        &json!({ "revisions": [styled], "elements": "all" }),
    );
    let mut dry_run = redaction.clone();
    dry_run["dry_run"] = json!(true);
    let preview = app.redact(&fixture.admin, &dry_run).await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
    assert_eq!(preview.body["drafts"]["drafts"], 1);

    let response = app.execute(&fixture.admin, &redaction).await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["affected"]["drafts"], 1);
    assert_eq!(app.draft_document(&shared_draft).await, shared);
    let rewritten = app.draft_document(&preset_draft).await;
    assert!(rewritten.to_string().contains("Own text."));
    assert!(
        !rewritten.to_string().contains(PRESET_SECRET),
        "{rewritten}"
    );
    assert!(
        !rewritten.to_string().contains("stylePreset"),
        "{rewritten}"
    );
    assert_eq!(rewritten["nodes"][OWN_INTRO]["style"], preset_style());
}
