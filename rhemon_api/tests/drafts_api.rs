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
    config::{
        ArticleConfig, DraftConfig, EmailVerificationConfig, RegistrationConfig, SessionConfig,
    },
    document_reads::DocumentReads,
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
const SECRET: &str = "Confidential unfinished sentence";
const SINGLE_READ_MEMORY_BYTES: u64 = 128 * 1024;

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";
const INTRO: &str = "00000000-0000-7000-8000-000000000003";
const PARAGRAPH: &str = "00000000-0000-7000-8000-000000000004";

fn document(title: &str, body: &str) -> Value {
    let title = if title.is_empty() {
        json!([])
    } else {
        json!([{ "type": "text", "text": title }])
    };
    json!({
        "schema": 1,
        "root": ROOT,
        "nodes": {
            ROOT: { "type": "article", "children": [HEADING, INTRO] },
            HEADING: { "type": "heading", "content": title },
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

    fn assert_not_stored(&self) {
        assert_eq!(self.headers[CACHE_CONTROL], "no-store", "{}", self.body);
    }
}

fn confirm_licence(path: &str, body: &Value) -> Value {
    let publishes = path == "/api/v1/articles"
        || path.ends_with("/revisions")
        || path.ends_with("/restore")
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
}

impl TestApp {
    fn new(pool: PgPool) -> Self {
        Self::with_draft_config(pool, &DraftConfig::default())
    }

    fn with_draft_config(pool: PgPool, drafts: &DraftConfig) -> Self {
        Self::with_configs(pool, drafts, &ArticleConfig::default())
    }

    fn with_configs(pool: PgPool, drafts: &DraftConfig, articles: &ArticleConfig) -> Self {
        Self::with_document_reads(pool, drafts, articles, Arc::default())
    }

    fn with_document_reads(
        pool: PgPool,
        drafts: &DraftConfig,
        articles: &ArticleConfig,
        document_reads: Arc<DocumentReads>,
    ) -> Self {
        let sessions = SessionConfig {
            login_rate_limit_requests: UNLIMITED_REQUESTS,
            login_identifier_limit: UNLIMITED_REQUESTS,
            ..SessionConfig::default()
        };
        let state = AppState::new(
            pool.clone(),
            &RegistrationConfig::default(),
            &EmailVerificationConfig::default(),
            &sessions,
            articles,
            TrustedProxies::default(),
            None,
        )
        .with_drafts(drafts)
        .with_document_reads(document_reads);
        Self {
            router: build_router(state),
            pool,
        }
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

    async fn write(
        &self,
        method: Method,
        path: &str,
        session: &Session,
        body: &Value,
    ) -> ApiResponse {
        self.send_raw(
            method,
            path,
            Some(session),
            Some(&session.csrf_token),
            Some(confirm_licence(path, body).to_string()),
        )
        .await
    }

    async fn read(&self, path: &str, session: Option<&Session>) -> ApiResponse {
        self.send_raw(Method::GET, path, session, None, None).await
    }

    async fn delete(&self, path: &str, session: &Session) -> ApiResponse {
        self.send_raw(
            Method::DELETE,
            path,
            Some(session),
            Some(&session.csrf_token),
            None,
        )
        .await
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

    async fn create_new_article_draft(&self, session: &Session, slug: Option<&str>) -> String {
        let mut body = json!({ "kind": "article", "document": document("Rhemon", SECRET) });
        if let Some(slug) = slug {
            body["slug"] = json!(slug);
            body["language"] = json!("en");
        }
        let response = self
            .write(Method::POST, "/api/v1/drafts", session, &body)
            .await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        response.body["draft"]["id"].as_str().unwrap().to_owned()
    }

    async fn publish_article(&self, session: &Session, slug: &str) -> (String, String) {
        let body = json!({
            "slug": slug,
            "language": "en",
            "summary": "Create article",
            "document": document("Rhemon", "Public text.")
        });
        let response = self
            .write(Method::POST, "/api/v1/articles", session, &body)
            .await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        (
            response.body["id"].as_str().unwrap().to_owned(),
            response.body["revision"]["id"].as_str().unwrap().to_owned(),
        )
    }

    async fn revision_count(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM article_revisions")
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_a_session_and_csrf_token(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let draft = app.create_new_article_draft(&jane, None).await;
    let path = format!("/api/v1/drafts/{draft}");
    let publish = format!("/api/v1/drafts/{draft}/publish");
    let create = json!({ "kind": "article", "document": document("Rhemon", "Text.") });
    let save = json!({ "version": 1, "document": document("Rhemon", "Text.") });
    let publication = json!({ "version": 1, "summary": "" });

    for path in ["/api/v1/drafts", path.as_str()] {
        let anonymous = app.read(path, None).await;
        assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
        assert_eq!(anonymous.error_code(), "unauthenticated");
        anonymous.assert_not_stored();
    }

    for (method, path, body) in [
        (Method::POST, "/api/v1/drafts", Some(&create)),
        (Method::PUT, path.as_str(), Some(&save)),
        (Method::DELETE, &format!("{path}?version=1"), None),
        (Method::POST, publish.as_str(), Some(&publication)),
    ] {
        let body = body.map(Value::to_string);
        let anonymous = app
            .send_raw(method.clone(), path, None, None, body.clone())
            .await;
        assert_eq!(
            anonymous.status,
            StatusCode::UNAUTHORIZED,
            "{method} {path}"
        );
        anonymous.assert_not_stored();

        let without_token = app
            .send_raw(method.clone(), path, Some(&jane), None, body.clone())
            .await;
        assert_eq!(
            without_token.status,
            StatusCode::FORBIDDEN,
            "{method} {path}"
        );
        assert_eq!(without_token.error_code(), "csrf_token_invalid");
        without_token.assert_not_stored();

        let wrong_token = app
            .send_raw(
                method.clone(),
                path,
                Some(&jane),
                Some(&"0".repeat(64)),
                body,
            )
            .await;
        assert_eq!(wrong_token.status, StatusCode::FORBIDDEN, "{method} {path}");
    }

    let found = app.read(&path, Some(&jane)).await;
    assert_eq!(found.status, StatusCode::OK);
    assert_eq!(found.body["draft"]["version"], 1);
    assert_eq!(app.revision_count().await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn manages_drafts_with_optimistic_versions(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;

    let created = app
        .write(
            Method::POST,
            "/api/v1/drafts",
            &jane,
            &json!({ "kind": "article", "slug": "rhemon", "language": "en", "document": document("", "Draft.") }),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    created.assert_not_stored();
    let id = created.body["draft"]["id"].as_str().unwrap().to_owned();
    let path = format!("/api/v1/drafts/{id}");
    assert_eq!(created.headers[LOCATION], path.as_str());
    assert_eq!(created.body["draft"]["kind"], "article");
    assert_eq!(created.body["draft"]["version"], 1);
    assert_eq!(created.body["draft"]["slug"], "rhemon");
    assert_eq!(created.body["draft"]["article_id"], Value::Null);
    assert_eq!(created.body["draft"]["base_revision_id"], Value::Null);
    assert_eq!(created.body["draft"]["title"], "");
    assert_eq!(
        created.body["diagnostics"],
        json!([{ "code": "invalid_text", "location": HEADING }])
    );
    assert_eq!(created.body["diagnostics_truncated"], false);
    assert!(created.body.get("document").is_none());

    let found = app.read(&path, Some(&jane)).await;
    assert_eq!(found.status, StatusCode::OK);
    found.assert_not_stored();
    assert_eq!(found.body["draft"], created.body["draft"]);
    assert_eq!(
        found.body["document"]["nodes"][INTRO]["blocks"][0]["id"],
        PARAGRAPH
    );
    assert_eq!(found.body["diagnostics"], created.body["diagnostics"]);

    let saved = app
        .write(
            Method::PUT,
            &path,
            &jane,
            &json!({ "version": 1, "document": document("Rhemon", "Saved.") }),
        )
        .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    saved.assert_not_stored();
    assert_eq!(saved.body["draft"]["version"], 2);
    assert_eq!(saved.body["draft"]["title"], "Rhemon");
    assert_eq!(saved.body["diagnostics"], json!([]));

    let stale = app
        .write(
            Method::PUT,
            &path,
            &jane,
            &json!({ "version": 1, "document": document("Rhemon", "Other tab.") }),
        )
        .await;
    assert_eq!(stale.status, StatusCode::CONFLICT);
    assert_eq!(stale.error_code(), "draft_conflict");
    assert_eq!(stale.body["error"]["details"]["current_version"], 2);
    stale.assert_not_stored();

    let listed = app.read("/api/v1/drafts", Some(&jane)).await;
    assert_eq!(listed.status, StatusCode::OK);
    listed.assert_not_stored();
    assert_eq!(listed.body["drafts"], json!([saved.body["draft"]]));

    for query in ["", "?version=0", "?version=abc"] {
        let invalid = app.delete(&format!("{path}{query}"), &jane).await;
        assert_eq!(invalid.status, StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(invalid.error_code(), "invalid_version");
    }
    let stale_delete = app.delete(&format!("{path}?version=1"), &jane).await;
    assert_eq!(stale_delete.error_code(), "draft_conflict");
    let deleted = app.delete(&format!("{path}?version=2"), &jane).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    deleted.assert_not_stored();

    let gone = app.read(&path, Some(&jane)).await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
    gone.assert_not_stored();
}

#[sqlx::test(migrations = "../migrations")]
async fn hides_drafts_of_other_accounts(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let draft = app.create_new_article_draft(&jane, Some("rhemon")).await;
    let missing = Uuid::now_v7().to_string();

    let mut responses = Vec::new();
    for id in [draft.as_str(), missing.as_str()] {
        let path = format!("/api/v1/drafts/{id}");
        responses.push(vec![
            app.read(&path, Some(&john)).await,
            app.write(
                Method::PUT,
                &path,
                &john,
                &json!({ "version": 1, "document": document("Rhemon", "Overwritten.") }),
            )
            .await,
            app.delete(&format!("{path}?version=1"), &john).await,
            app.write(
                Method::POST,
                &format!("{path}/publish"),
                &john,
                &json!({ "version": 1, "summary": "" }),
            )
            .await,
        ]);
    }
    for (foreign, absent) in responses[0].iter().zip(&responses[1]) {
        assert_eq!(foreign.status, StatusCode::NOT_FOUND);
        assert_eq!(foreign.body, absent.body);
        assert_eq!(foreign.status, absent.status);
        foreign.assert_not_stored();
    }
    let malformed = app.read("/api/v1/drafts/not-a-draft", Some(&john)).await;
    assert_eq!(malformed.status, StatusCode::NOT_FOUND);
    assert_eq!(malformed.body, responses[1][0].body);

    let listed = app.read("/api/v1/drafts", Some(&john)).await;
    assert_eq!(listed.body["drafts"], json!([]));
    let own = app
        .read(&format!("/api/v1/drafts/{draft}"), Some(&jane))
        .await;
    assert_eq!(own.body["draft"]["version"], 1);
    assert_eq!(app.revision_count().await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn binds_at_most_one_draft_per_account_to_an_article(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let (other, _) = app.publish_article(&jane, "other").await;
    let (article, revision) = app.publish_article(&jane, "rhemon").await;
    let body = json!({
        "kind": "article",
        "article_id": article,
        "base_revision_id": revision,
        "document": document("Rhemon", SECRET)
    });

    let first = app
        .write(Method::POST, "/api/v1/drafts", &jane, &body)
        .await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.body);
    assert_eq!(first.body["draft"]["article_id"], article.as_str());
    assert_eq!(first.body["draft"]["base_revision_id"], revision.as_str());
    let second = app
        .write(Method::POST, "/api/v1/drafts", &jane, &body)
        .await;
    assert_eq!(second.status, StatusCode::CONFLICT);
    assert_eq!(second.error_code(), "draft_exists");
    assert_eq!(
        second.body["error"]["details"]["draft_id"],
        first.body["draft"]["id"]
    );

    let filtered = app
        .read(&format!("/api/v1/drafts?article={article}"), Some(&jane))
        .await;
    assert_eq!(filtered.body["drafts"], json!([first.body["draft"]]));
    let invalid_filter = app.read("/api/v1/drafts?article=rhemon", Some(&jane)).await;
    assert_eq!(invalid_filter.status, StatusCode::BAD_REQUEST);
    assert_eq!(invalid_filter.error_code(), "invalid_query");

    for (target, code) in [
        (json!({ "kind": "page" }), "invalid_draft_kind"),
        (
            json!({ "kind": "article", "article_id": article }),
            "invalid_draft_target",
        ),
        (
            json!({ "kind": "article", "article_id": article, "base_revision_id": revision, "slug": "other" }),
            "invalid_draft_target",
        ),
        (
            json!({ "kind": "article", "article_id": other, "base_revision_id": revision }),
            "invalid_base_revision",
        ),
        (
            json!({ "kind": "article", "slug": "Not A Slug" }),
            "invalid_slug",
        ),
    ] {
        let mut body = target;
        body["document"] = document("Rhemon", "Text.");
        let rejected = app
            .write(Method::POST, "/api/v1/drafts", &jane, &body)
            .await;
        assert_eq!(rejected.status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(rejected.error_code(), code, "{body}");
        rejected.assert_not_stored();
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_drafts_once_and_replays_lost_responses(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let draft = app.create_new_article_draft(&jane, Some("rhemon")).await;
    let path = format!("/api/v1/drafts/{draft}/publish");
    let request = json!({ "version": 1, "summary": "First publication" });

    let published = app.write(Method::POST, &path, &jane, &request).await;
    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
    published.assert_not_stored();
    let article = published.body["id"].as_str().unwrap();
    let revision = published.body["revision"]["id"].as_str().unwrap();
    assert_eq!(
        published.headers[LOCATION],
        format!("/api/v1/articles/{article}").as_str()
    );
    assert_eq!(published.body["slug"], "rhemon");
    assert_eq!(published.body["revision"]["summary"], "First publication");
    assert_eq!(
        published.body["revision"]["author"]["id"],
        jane.user_id.as_uuid().to_string()
    );
    let public = app.read(&format!("/api/v1/articles/{article}"), None).await;
    assert_eq!(public.body, published.body);

    let replayed = app.write(Method::POST, &path, &jane, &request).await;
    assert_eq!(replayed.status, StatusCode::CREATED);
    assert_eq!(replayed.body, published.body);
    assert_eq!(replayed.headers[LOCATION], published.headers[LOCATION]);
    assert_eq!(app.revision_count().await, 1);

    let expected_details = json!({ "article_id": article, "revision_id": revision });
    for different in [
        json!({ "version": 1, "summary": "Another summary" }),
        json!({ "version": 2, "summary": "First publication" }),
    ] {
        let rejected = app.write(Method::POST, &path, &jane, &different).await;
        assert_eq!(rejected.status, StatusCode::CONFLICT, "{different}");
        assert_eq!(rejected.error_code(), "draft_published");
        assert_eq!(rejected.body["error"]["details"], expected_details);
    }
    let draft_path = format!("/api/v1/drafts/{draft}");
    let read = app.read(&draft_path, Some(&jane)).await;
    assert_eq!(read.error_code(), "draft_published");
    read.assert_not_stored();
    let saved = app
        .write(
            Method::PUT,
            &draft_path,
            &jane,
            &json!({ "version": 1, "document": document("Rhemon", "Late autosave.") }),
        )
        .await;
    assert_eq!(saved.error_code(), "draft_published");
    assert_eq!(saved.body["error"]["details"], expected_details);

    let john = app.sign_in("john").await;
    let foreign = app.write(Method::POST, &path, &john, &request).await;
    assert_eq!(foreign.status, StatusCode::NOT_FOUND);
    assert_eq!(app.revision_count().await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_drafts_when_publishing_fails(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let (article, revision) = app.publish_article(&jane, "rhemon").await;
    let created = app
        .write(
            Method::POST,
            "/api/v1/drafts",
            &jane,
            &json!({
                "kind": "article",
                "article_id": article,
                "base_revision_id": revision,
                "document": document("", "Edit.")
            }),
        )
        .await;
    let draft = created.body["draft"]["id"].as_str().unwrap().to_owned();
    let path = format!("/api/v1/drafts/{draft}/publish");

    let invalid = app
        .write(
            Method::POST,
            &path,
            &jane,
            &json!({ "version": 1, "summary": "Edit" }),
        )
        .await;
    assert_eq!(invalid.status, StatusCode::BAD_REQUEST, "{}", invalid.body);
    assert_eq!(invalid.error_code(), "invalid_text");
    invalid.assert_not_stored();

    app.write(
        Method::PUT,
        &format!("/api/v1/drafts/{draft}"),
        &jane,
        &json!({ "version": 1, "document": document("Rhemon", "Edit.") }),
    )
    .await;
    let concurrent = app
        .write(
            Method::POST,
            &format!("/api/v1/articles/{article}/revisions"),
            &jane,
            &json!({
                "base_revision_id": revision,
                "summary": "Direct edit",
                "document": document("Rhemon", "Direct.")
            }),
        )
        .await;
    assert_eq!(
        concurrent.status,
        StatusCode::CREATED,
        "{}",
        concurrent.body
    );

    let stale = app
        .write(
            Method::POST,
            &path,
            &jane,
            &json!({ "version": 2, "summary": "Edit" }),
        )
        .await;
    assert_eq!(stale.status, StatusCode::CONFLICT);
    assert_eq!(stale.error_code(), "revision_conflict");
    assert_eq!(
        stale.body["error"]["details"]["head_revision_id"],
        concurrent.body["revision"]["id"]
    );
    let kept = app
        .read(&format!("/api/v1/drafts/{draft}"), Some(&jane))
        .await;
    assert_eq!(kept.status, StatusCode::OK);
    assert_eq!(kept.body["draft"]["version"], 2);
    assert_eq!(kept.body["draft"]["base_revision_id"], revision.as_str());
    assert_eq!(app.revision_count().await, 2);
}

fn too_tall_document() -> Value {
    let mut document = document("Rhemon", "Tall.");
    document["nodes"][ROOT]["layouts"] =
        json!({ "wide": { "mode": "free", "width": 1200, "height": 50_001 } });
    for (node, y) in [(HEADING, 0), (INTRO, 100)] {
        document["nodes"][node]["frames"] =
            json!({ "wide": { "x": 0, "y": y, "width": 400, "height": 80, "z": 0 } });
    }
    document
}

#[sqlx::test(migrations = "../migrations")]
async fn saves_drafts_taller_than_the_limit_but_refuses_to_publish_them(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let created = app
        .write(
            Method::POST,
            "/api/v1/drafts",
            &jane,
            &json!({ "kind": "article", "slug": "tall", "language": "en", "document": too_tall_document() }),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let draft = created.body["draft"]["id"].as_str().unwrap().to_owned();
    let saved = app
        .write(
            Method::PUT,
            &format!("/api/v1/drafts/{draft}"),
            &jane,
            &json!({ "version": 1, "document": too_tall_document() }),
        )
        .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);

    let published = app
        .write(
            Method::POST,
            &format!("/api/v1/drafts/{draft}/publish"),
            &jane,
            &json!({ "version": 2, "summary": "" }),
        )
        .await;

    assert_eq!(
        published.status,
        StatusCode::BAD_REQUEST,
        "{}",
        published.body
    );
    assert_eq!(published.error_code(), "canvas_too_tall");
    assert_eq!(published.body["error"]["details"]["location"], ROOT);
    let kept = app
        .read(&format!("/api/v1/drafts/{draft}"), Some(&jane))
        .await;
    assert_eq!(kept.status, StatusCode::OK);
    assert_eq!(kept.body["draft"]["version"], 2);
    assert_eq!(app.revision_count().await, 0);
}

fn grouped_document(facts_entries: Value, child_frames: bool) -> Value {
    let group = "00000000-0000-7000-8000-000000000010";
    let row = "00000000-0000-7000-8000-000000000011";
    let shape = "00000000-0000-7000-8000-000000000012";
    let facts = "00000000-0000-7000-8000-000000000013";
    let frame = |y: u32| json!({ "wide": { "x": 0, "y": y, "width": 400, "height": 80, "z": 0 } });
    let mut document = document("Rhemon", "Grouped.");
    document["nodes"][ROOT]["children"] = json!([HEADING, INTRO, group]);
    document["nodes"][ROOT]["layouts"] =
        json!({ "wide": { "mode": "free", "width": 1200, "height": 900 } });
    document["nodes"][HEADING]["frames"] = frame(0);
    document["nodes"][INTRO]["frames"] = frame(100);
    document["nodes"][group] = json!({
        "type": "group",
        "children": [row],
        "layouts": { "wide": { "mode": "free", "width": 600, "height": 300 } },
        "frames": frame(200)
    });
    document["nodes"][row] = json!({
        "type": "group",
        "children": [shape, facts],
        "layouts": {
            "wide": { "mode": "auto", "direction": "row", "gap": 16, "padding": 8, "align": "center" }
        },
        "frames": frame(0)
    });
    document["nodes"][shape] = json!({ "type": "shape", "shape": "ellipse", "fill": "#336699" });
    document["nodes"][facts] = json!({ "type": "facts", "entries": facts_entries });
    if child_frames {
        document["nodes"][shape]["frames"] = frame(0);
    }
    document
}

#[sqlx::test(migrations = "../migrations")]
async fn validates_groups_in_drafts_and_publications(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let facts = "00000000-0000-7000-8000-000000000013";

    let misplaced = app
        .write(
            Method::POST,
            "/api/v1/drafts",
            &jane,
            &json!({ "kind": "article", "document": grouped_document(json!([]), true) }),
        )
        .await;
    assert_eq!(
        misplaced.status,
        StatusCode::BAD_REQUEST,
        "{}",
        misplaced.body
    );
    assert_eq!(misplaced.error_code(), "frame_without_layout");

    let created = app
        .write(
            Method::POST,
            "/api/v1/drafts",
            &jane,
            &json!({
                "kind": "article",
                "slug": "basalt",
                "language": "en",
                "document": grouped_document(json!([]), false)
            }),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    assert_eq!(
        created.body["diagnostics"],
        json!([{ "code": "invalid_node", "location": facts }])
    );
    let draft = created.body["draft"]["id"].as_str().unwrap().to_owned();
    let publish_path = format!("/api/v1/drafts/{draft}/publish");

    let unfinished = app
        .write(
            Method::POST,
            &publish_path,
            &jane,
            &json!({ "version": 1, "summary": "Basalt" }),
        )
        .await;
    assert_eq!(unfinished.status, StatusCode::BAD_REQUEST);
    assert_eq!(unfinished.error_code(), "invalid_node");

    let finished = grouped_document(
        json!([{
            "id": "00000000-0000-7000-8000-000000000014",
            "label": [{ "type": "text", "text": "Rock" }],
            "value": [{ "type": "text", "text": "Basalt" }]
        }]),
        false,
    );
    let saved = app
        .write(
            Method::PUT,
            &format!("/api/v1/drafts/{draft}"),
            &jane,
            &json!({ "version": 1, "document": finished }),
        )
        .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    assert_eq!(saved.body["diagnostics"], json!([]));

    let published = app
        .write(
            Method::POST,
            &publish_path,
            &jane,
            &json!({ "version": 2, "summary": "Basalt" }),
        )
        .await;
    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
    let article = published.body["id"].as_str().unwrap();
    let stored = app.read(&format!("/api/v1/articles/{article}"), None).await;
    assert_eq!(stored.status, StatusCode::OK, "{}", stored.body);
    let mut expected = finished;
    expected["sources"] = json!({});
    assert_eq!(stored.body["document"], expected);
}

#[sqlx::test(migrations = "../migrations")]
async fn stores_and_publishes_paths_unchanged(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let path = "00000000-0000-7000-8000-000000000020";
    let mut drawing = document("Rhemon", "Drawn.");
    drawing["nodes"][ROOT]["children"] = json!([HEADING, INTRO, path]);
    drawing["nodes"][path] = json!({
        "type": "path",
        "width": 120,
        "height": 60.5,
        "points": [
            { "x": 0, "y": 30.25, "out": { "x": 12.5, "y": -30 } },
            { "x": 120, "y": 0, "in": { "x": -40, "y": 0 } },
            { "x": 60, "y": 60.5 }
        ],
        "closed": true,
        "fill": "#ffcc0080",
        "stroke": { "color": "#1c1917", "width": 2.5 },
        "alt": "A hand-drawn leaf"
    });

    let mut markup = drawing.clone();
    markup["nodes"][path]["points"] = json!("M0 0L10 10");
    let rejected = app
        .write(
            Method::POST,
            "/api/v1/drafts",
            &jane,
            &json!({ "kind": "article", "document": markup }),
        )
        .await;
    assert_eq!(
        rejected.status,
        StatusCode::BAD_REQUEST,
        "{}",
        rejected.body
    );
    assert_eq!(rejected.error_code(), "invalid_path");
    assert_eq!(rejected.body["error"]["details"]["location"], path);

    let created = app
        .write(
            Method::POST,
            "/api/v1/drafts",
            &jane,
            &json!({ "kind": "article", "slug": "leaf", "language": "en", "document": drawing }),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    assert_eq!(created.body["diagnostics"], json!([]));
    let draft = created.body["draft"]["id"].as_str().unwrap().to_owned();
    let mut expected = drawing;
    expected["sources"] = json!({});
    let reloaded = app
        .read(&format!("/api/v1/drafts/{draft}"), Some(&jane))
        .await;
    assert_eq!(reloaded.body["document"], expected, "{}", reloaded.body);

    let published = app
        .write(
            Method::POST,
            &format!("/api/v1/drafts/{draft}/publish"),
            &jane,
            &json!({ "version": 1, "summary": "Leaf" }),
        )
        .await;
    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
    let article = published.body["id"].as_str().unwrap();
    let stored = app.read(&format!("/api/v1/articles/{article}"), None).await;
    assert_eq!(stored.body["document"], expected, "{}", stored.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn never_exposes_drafts_in_public_responses(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let (article, revision) = app.publish_article(&jane, "rhemon").await;
    app.write(
        Method::POST,
        "/api/v1/drafts",
        &jane,
        &json!({
            "kind": "article",
            "article_id": article,
            "base_revision_id": revision,
            "document": document("Secret title", SECRET)
        }),
    )
    .await;
    app.create_new_article_draft(&jane, Some("secret-slug"))
        .await;

    for path in [
        "/api/v1/articles".to_owned(),
        "/api/v1/articles/en:rhemon".to_owned(),
        format!("/api/v1/articles/{article}"),
        format!("/api/v1/articles/{article}/revisions"),
        format!("/api/v1/articles/{article}/revisions/{revision}"),
        "/api/v1/articles/random".to_owned(),
    ] {
        for session in [None, Some(&jane)] {
            let response = app.read(&path, session).await;
            assert_eq!(response.status, StatusCode::OK, "{path}");
            let text = response.body.to_string();
            assert!(!text.contains(SECRET), "{path}");
            assert!(!text.contains("Secret title"), "{path}");
            assert!(!text.contains("secret-slug"), "{path}");
        }
    }
    let unpublished = app
        .read("/api/v1/articles/en:secret-slug", Some(&jane))
        .await;
    assert_eq!(unpublished.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_writes_before_reading_documents(pool: PgPool) {
    let drafts = DraftConfig {
        save_limit: 2,
        ..DraftConfig::default()
    };
    let app = TestApp::with_draft_config(pool, &drafts);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    app.create_new_article_draft(&jane, None).await;
    let malformed = app
        .send_raw(
            Method::POST,
            "/api/v1/drafts",
            Some(&jane),
            Some(&jane.csrf_token),
            Some("{ not json".to_owned()),
        )
        .await;
    assert_eq!(malformed.status, StatusCode::BAD_REQUEST);

    let limited = app
        .send_raw(
            Method::POST,
            "/api/v1/drafts",
            Some(&jane),
            Some(&jane.csrf_token),
            Some("{ not json".to_owned()),
        )
        .await;
    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(limited.headers.contains_key(RETRY_AFTER));
    limited.assert_not_stored();

    let reads = app.read("/api/v1/drafts", Some(&jane)).await;
    assert_eq!(reads.status, StatusCode::OK);
    app.create_new_article_draft(&john, None).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn reports_exhausted_quotas(pool: PgPool) {
    let drafts = DraftConfig {
        draft_limit: 1,
        ..DraftConfig::default()
    };
    let app = TestApp::with_draft_config(pool, &drafts);
    let jane = app.sign_in("jane").await;
    app.create_new_article_draft(&jane, None).await;

    let rejected = app
        .write(
            Method::POST,
            "/api/v1/drafts",
            &jane,
            &json!({ "kind": "article", "document": document("Rhemon", "Second.") }),
        )
        .await;

    assert_eq!(rejected.status, StatusCode::CONFLICT);
    assert_eq!(rejected.error_code(), "draft_quota_exceeded");
    let details = &rejected.body["error"]["details"];
    assert_eq!(details["drafts"], 1);
    assert_eq!(details["draft_limit"], 1);
    assert_eq!(details["quota_bytes"], drafts.quota_bytes);
    assert!(details["stored_bytes"].as_u64().unwrap() > 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn replays_publications_even_when_the_publishing_limit_is_exhausted(pool: PgPool) {
    let articles = ArticleConfig {
        publish_limit: 1,
        ..ArticleConfig::default()
    };
    let app = TestApp::with_configs(pool, &DraftConfig::default(), &articles);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let draft = app.create_new_article_draft(&jane, Some("rhemon")).await;
    let next = app.create_new_article_draft(&jane, Some("second")).await;
    let path = format!("/api/v1/drafts/{draft}/publish");
    let request = json!({ "version": 1, "summary": "Publish" });

    let published = app.write(Method::POST, &path, &jane, &request).await;
    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);

    let replayed = app.write(Method::POST, &path, &jane, &request).await;
    assert_eq!(replayed.status, StatusCode::CREATED, "{}", replayed.body);
    assert_eq!(replayed.body, published.body);
    replayed.assert_not_stored();

    let different = app
        .write(
            Method::POST,
            &path,
            &jane,
            &json!({ "version": 1, "summary": "Other" }),
        )
        .await;
    assert_eq!(different.error_code(), "draft_published");

    let limited = app
        .write(
            Method::POST,
            &format!("/api/v1/drafts/{next}/publish"),
            &jane,
            &request,
        )
        .await;
    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    limited.assert_not_stored();

    let foreign = app.write(Method::POST, &path, &john, &request).await;
    assert_eq!(foreign.status, StatusCode::NOT_FOUND);
    assert_eq!(app.revision_count().await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn answers_busy_while_document_reads_are_exhausted(pool: PgPool) {
    let reads = Arc::new(DocumentReads::new(
        NonZeroU64::new(SINGLE_READ_MEMORY_BYTES).unwrap(),
    ));
    let app = TestApp::with_document_reads(
        pool,
        &DraftConfig::default(),
        &ArticleConfig::default(),
        Arc::clone(&reads),
    );
    let jane = app.sign_in("jane").await;
    let draft = app.create_new_article_draft(&jane, Some("rhemon")).await;
    let path = format!("/api/v1/drafts/{draft}/publish");
    let request = json!({ "version": 1, "summary": "Publish" });
    let published = app.write(Method::POST, &path, &jane, &request).await;
    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
    let article = format!(
        "/api/v1/articles/{}",
        published.body["id"].as_str().unwrap()
    );

    let held = reads.reserve(u64::MAX).await.unwrap();
    for busy in [
        app.read(&article, None).await,
        app.write(Method::POST, &path, &jane, &request).await,
    ] {
        assert_eq!(
            busy.status,
            StatusCode::SERVICE_UNAVAILABLE,
            "{}",
            busy.body
        );
        assert_eq!(busy.error_code(), "service_busy");
        assert_eq!(busy.headers[RETRY_AFTER], "5");
    }
    drop(held);

    let read = app.read(&article, None).await;
    assert_eq!(read.status, StatusCode::OK, "{}", read.body);
    let replayed = app.write(Method::POST, &path, &jane, &request).await;
    assert_eq!(replayed.status, StatusCode::CREATED, "{}", replayed.body);
    assert_eq!(replayed.body, published.body);
    assert_eq!(app.revision_count().await, 1);
}

async fn insert_stored_draft(app: &TestApp, owner: &Session, document: &Value) -> String {
    let id = Uuid::now_v7();
    let encoded = document.to_string();
    let mut transaction = app.pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO document_drafts
             (id, owner_id, kind, schema_version, document, document_bytes, title)
         VALUES ($1, $2, 'article', 1, $3::jsonb, $4, 'Rhemon')",
    )
    .bind(id)
    .bind(owner.user_id)
    .bind(&encoded)
    .bind(i32::try_from(encoded.len()).unwrap())
    .execute(&mut *transaction)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO article_drafts (draft_id, kind, owner_id, proposed_slug, language)
         VALUES ($1, 'article', $2, 'rhemon', 'en')",
    )
    .bind(id)
    .bind(owner.user_id)
    .execute(&mut *transaction)
    .await
    .unwrap();
    transaction.commit().await.unwrap();
    id.to_string()
}

async fn stored_draft(app: &TestApp, draft: &str) -> (i64, Value) {
    sqlx::query_as("SELECT version, document FROM document_drafts WHERE id = $1::uuid")
        .bind(draft)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

fn document_from_a_newer_server() -> Value {
    let group = "00000000-0000-7000-8000-000000000009";
    json!({
        "schema": 1,
        "root": ROOT,
        "nodes": {
            ROOT: {
                "type": "article",
                "children": [HEADING, group],
                "layouts": { "wide": { "mode": "free", "width": 1000, "height": 800 } }
            },
            HEADING: {
                "type": "heading",
                "content": [{ "type": "text", "text": "Rhemon" }],
                "frames": { "wide": { "x": 40, "y": 40, "width": 600, "height": 80, "z": 1 } }
            },
            group: {
                "type": "group",
                "children": [INTRO],
                "layouts": { "wide": { "mode": "auto", "direction": "column", "gap": 8 } },
                "frames": { "wide": { "x": 40, "y": 200, "width": 600, "height": 300, "z": 2 } }
            },
            INTRO: {
                "type": "text",
                "blocks": [{
                    "type": "paragraph",
                    "id": PARAGRAPH,
                    "content": [{ "type": "text", "text": SECRET }]
                }]
            }
        },
        "sources": {}
    })
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_drafts_this_server_cannot_read_without_changing_them(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let mut newer_schema = document("Rhemon", "Text.");
    newer_schema["schema"] = json!(99);

    for (document, code) in [
        (document_from_a_newer_server(), "unsupported_document"),
        (newer_schema, "unsupported_schema_version"),
    ] {
        let draft = insert_stored_draft(&app, &jane, &document).await;
        let before = stored_draft(&app, &draft).await;
        let path = format!("/api/v1/drafts/{draft}");

        let read = app.read(&path, Some(&jane)).await;
        assert_eq!(read.status, StatusCode::CONFLICT, "{}", read.body);
        assert_eq!(read.error_code(), code);
        read.assert_not_stored();
        assert!(!read.body.to_string().contains(SECRET));

        let published = app
            .write(
                Method::POST,
                &format!("{path}/publish"),
                &jane,
                &json!({ "version": 1, "summary": "Publish" }),
            )
            .await;
        assert_eq!(published.status, StatusCode::CONFLICT, "{}", published.body);
        assert_eq!(published.error_code(), code);
        published.assert_not_stored();

        assert_eq!(stored_draft(&app, &draft).await, before);
        let listed = app.read("/api/v1/drafts", Some(&jane)).await;
        assert!(
            listed.body["drafts"]
                .as_array()
                .unwrap()
                .iter()
                .any(|entry| entry["id"] == draft.as_str())
        );
        let deleted = app.delete(&format!("{path}?version=1"), &jane).await;
        assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    }
    assert_eq!(app.revision_count().await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_new_articles_in_the_language_of_their_draft(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let create = |language: Value| json!({ "kind": "article", "slug": "rhemon", "language": language, "document": document("Rhemon", "Draft.") });
    for language in ["xx", "", "deutsch"] {
        let invalid = app
            .write(
                Method::POST,
                "/api/v1/drafts",
                &jane,
                &create(json!(language)),
            )
            .await;
        assert_eq!(invalid.status, StatusCode::BAD_REQUEST, "{language}");
        assert_eq!(invalid.error_code(), "invalid_language");
    }

    let without = app.create_new_article_draft(&jane, None).await;
    let without = app
        .read(&format!("/api/v1/drafts/{without}"), Some(&jane))
        .await;
    assert_eq!(without.body["draft"]["language"], "und");

    let created = app
        .write(
            Method::POST,
            "/api/v1/drafts",
            &jane,
            &create(json!("PT-br")),
        )
        .await;
    assert_eq!(created.body["draft"]["language"], "pt-BR");
    let path = format!(
        "/api/v1/drafts/{}",
        created.body["draft"]["id"].as_str().unwrap()
    );
    for (version, language, expected) in [
        (1, None, "pt-BR"),
        (2, Some("de"), "de"),
        (3, Some("und"), "und"),
        (4, Some("zh-hant"), "zh-Hant"),
    ] {
        let mut body = json!({ "version": version, "document": document("Rhemon", "Saved.") });
        if let Some(language) = language {
            body["language"] = json!(language);
        }
        let saved = app.write(Method::PUT, &path, &jane, &body).await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
        assert_eq!(saved.body["draft"]["language"], expected);
    }
    let listed = app.read("/api/v1/drafts?limit=1", Some(&jane)).await;
    assert_eq!(listed.body["drafts"][0]["language"], "zh-Hant");

    let published = app
        .write(
            Method::POST,
            &format!("{path}/publish"),
            &jane,
            &json!({ "version": 5, "summary": "" }),
        )
        .await;
    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
    assert_eq!(published.body["language"], "zh-Hant");
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_languages_in_drafts_of_existing_articles(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let (article, revision) = app.publish_article(&jane, "rhemon").await;
    let mut body = json!({
        "kind": "article",
        "article_id": article,
        "base_revision_id": revision,
        "language": "de",
        "document": document("Rhemon", "Edit.")
    });
    let rejected = app
        .write(Method::POST, "/api/v1/drafts", &jane, &body)
        .await;
    assert_eq!(rejected.status, StatusCode::BAD_REQUEST);
    assert_eq!(rejected.error_code(), "invalid_draft_target");

    body.as_object_mut().unwrap().remove("language");
    let created = app
        .write(Method::POST, "/api/v1/drafts", &jane, &body)
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    assert_eq!(created.body["draft"]["language"], "en");
    let path = format!(
        "/api/v1/drafts/{}",
        created.body["draft"]["id"].as_str().unwrap()
    );
    let saved = app
        .write(
            Method::PUT,
            &path,
            &jane,
            &json!({ "version": 1, "language": "de", "document": document("Rhemon", "Edit.") }),
        )
        .await;
    assert_eq!(saved.status, StatusCode::BAD_REQUEST);
    assert_eq!(saved.error_code(), "invalid_draft_target");
    let kept = app.read(&path, Some(&jane)).await;
    assert_eq!(kept.body["draft"], created.body["draft"]);
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_new_articles_only_with_a_slug_and_a_language(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let draft = app.create_new_article_draft(&jane, None).await;
    let path = format!("/api/v1/drafts/{draft}");

    for (version, change, code) in [
        (1, json!({}), "slug_required"),
        (2, json!({ "slug": "de" }), "language_required"),
        (3, json!({ "language": "und" }), "language_required"),
    ] {
        let mut body = json!({ "version": version, "document": document("Rhemon", "Draft.") });
        body.as_object_mut()
            .unwrap()
            .extend(change.as_object().unwrap().clone());
        let saved = app.write(Method::PUT, &path, &jane, &body).await;
        assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
        let rejected = app
            .write(
                Method::POST,
                &format!("{path}/publish"),
                &jane,
                &json!({ "version": version + 1, "summary": "" }),
            )
            .await;
        assert_eq!(rejected.status, StatusCode::BAD_REQUEST, "{change}");
        assert_eq!(rejected.error_code(), code, "{change}");
        rejected.assert_not_stored();
    }
    assert_eq!(app.revision_count().await, 0);

    let completed = json!({
        "version": 4,
        "language": "de",
        "document": document("Rhemon", "Draft.")
    });
    let saved = app.write(Method::PUT, &path, &jane, &completed).await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    let published = app
        .write(
            Method::POST,
            &format!("{path}/publish"),
            &jane,
            &json!({ "version": 5, "summary": "" }),
        )
        .await;
    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
    assert_eq!(published.body["slug"], "de");
    assert_eq!(published.body["language"], "de");
}
