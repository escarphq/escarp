// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

#[path = "common/undetermined_articles.rs"]
mod undetermined_articles;

use std::{net::SocketAddr, num::NonZeroUsize, time::Duration};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{
        HeaderMap, Method, Request, StatusCode,
        header::{
            CACHE_CONTROL, CONTENT_TYPE, COOKIE, ETAG, IF_NONE_MATCH, RETRY_AFTER, SET_COOKIE,
        },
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
    state::AppState,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use undetermined_articles::insert_undetermined_article;
use uuid::Uuid;

const CLIENT: &str = "198.51.100.7";
const PASSWORD: &str = "correct horse battery staple";
const UNLIMITED_REQUESTS: u32 = 1_000;
const CSRF_HEADER: &str = "x-csrf-token";
const VALIDITY: Duration = Duration::from_secs(3600);
const ARTICLE_CHANGES_PER_DAY: usize = 5;
const ACCOUNT_CHANGES_PER_DAY: usize = 30;

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";
const INTRO: &str = "00000000-0000-7000-8000-000000000003";
const PARAGRAPH: &str = "00000000-0000-7000-8000-000000000004";

fn document(title: &str) -> Value {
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
                    "content": [{ "type": "text", "text": "Public text." }]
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

    fn detail(&self, key: &str) -> &str {
        self.body["error"]["details"][key].as_str().unwrap()
    }

    fn id(&self) -> &str {
        self.body["id"].as_str().unwrap()
    }

    fn revision_id(&self) -> &str {
        self.body["revision"]["id"].as_str().unwrap()
    }

    fn changes(&self) -> &Vec<Value> {
        self.body["changes"].as_array().unwrap()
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
    fn state(pool: &PgPool) -> AppState {
        let sessions = SessionConfig {
            login_rate_limit_requests: UNLIMITED_REQUESTS,
            login_identifier_limit: UNLIMITED_REQUESTS,
            ..SessionConfig::default()
        };
        AppState::new(
            pool.clone(),
            &RegistrationConfig::default(),
            &EmailVerificationConfig::default(),
            &sessions,
            &ArticleConfig::default(),
            TrustedProxies::default(),
            None,
        )
        .with_drafts(&DraftConfig::default())
    }

    fn new(pool: PgPool) -> Self {
        Self {
            router: build_router(Self::state(&pool)),
            pool,
        }
    }

    async fn dispatch(&self, mut request: Request<Body>) -> ApiResponse {
        let peer = SocketAddr::new(CLIENT.parse().unwrap(), 50_000);
        request.extensions_mut().insert(ConnectInfo(peer));
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap_or(Value::Null)
        };
        ApiResponse {
            status,
            headers,
            body,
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
        let request = match body {
            Some(body) => builder
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(body))
                .unwrap(),
            None => builder.body(Body::empty()).unwrap(),
        };
        self.dispatch(request).await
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

    async fn read_with_tag(&self, path: &str, tag: &str) -> ApiResponse {
        let request = Request::get(path)
            .header(IF_NONE_MATCH, tag)
            .body(Body::empty())
            .unwrap();
        self.dispatch(request).await
    }

    async fn register_account(&self, username: &str) -> IdentityId {
        let hasher = PasswordHasher::new(NonZeroUsize::new(4).unwrap(), 16, VALIDITY);
        let registration = Registration::parse(
            username,
            None,
            &format!("{username}@example.com"),
            PASSWORD.to_owned(),
        )
        .unwrap();
        register_user(&self.pool, &hasher, registration, VALIDITY)
            .await
            .unwrap()
    }

    async fn verify_account(&self, user_id: IdentityId) {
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
    }

    async fn login(&self, username: &str) -> ApiResponse {
        let body = json!({ "identifier": username, "password": PASSWORD });
        self.send_raw(
            Method::POST,
            "/api/v1/auth/login",
            None,
            None,
            Some(body.to_string()),
        )
        .await
    }

    async fn sign_in(&self, username: &str) -> Session {
        let user_id = self.register_account(username).await;
        self.verify_account(user_id).await;
        let response = self.login(username).await;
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

    async fn publish_draft(&self, session: &Session, draft: &str, version: i64) -> ApiResponse {
        self.write(
            Method::POST,
            &format!("/api/v1/drafts/{draft}/publish"),
            session,
            &json!({ "version": version, "summary": "Translate" }),
        )
        .await
    }
}

impl TestApp {
    async fn create_article_with(
        &self,
        session: &Session,
        language: &str,
        slug: &str,
        text_kind: Option<&str>,
    ) -> ApiResponse {
        let mut body = json!({
            "slug": slug,
            "language": language,
            "summary": "Create article",
            "document": document(slug)
        });
        if let Some(text_kind) = text_kind {
            body["text_kind"] = json!(text_kind);
        }
        self.write(Method::POST, "/api/v1/articles", session, &body)
            .await
    }

    async fn create_article(&self, session: &Session, language: &str, slug: &str) -> ApiResponse {
        let response = self
            .create_article_with(session, language, slug, None)
            .await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        response
    }

    async fn change_text_kind(
        &self,
        session: &Session,
        article: &str,
        text_kind: &str,
        expected: &str,
    ) -> ApiResponse {
        self.write(
            Method::PUT,
            &format!("/api/v1/articles/{article}/text-kind"),
            session,
            &json!({ "text_kind": text_kind, "expected_kind": expected }),
        )
        .await
    }

    async fn change_text_kind_ok(
        &self,
        session: &Session,
        article: &str,
        text_kind: &str,
        expected: &str,
    ) -> ApiResponse {
        let response = self
            .change_text_kind(session, article, text_kind, expected)
            .await;
        assert_eq!(response.status, StatusCode::OK, "{}", response.body);
        response
    }

    async fn history(&self, article: &str, query: &str) -> ApiResponse {
        let response = self
            .read(
                &format!("/api/v1/articles/{article}/language-address-changes{query}"),
                None,
            )
            .await;
        assert_eq!(response.status, StatusCode::OK, "{}", response.body);
        response
    }

    async fn get_ok(&self, path: &str) -> ApiResponse {
        let response = self.read(path, None).await;
        assert_eq!(response.status, StatusCode::OK, "{}", response.body);
        response
    }

    async fn create_draft(&self, session: &Session, fields: Value) -> ApiResponse {
        let mut body = json!({ "kind": "article", "document": document("Draft") });
        body.as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        self.write(Method::POST, "/api/v1/drafts", session, &body)
            .await
    }

    async fn revision_count(&self, article: &str) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM article_revisions WHERE article_id = $1")
            .bind(Uuid::parse_str(article).unwrap())
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn history_rows(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM article_text_kind_changes")
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn insert_changes(
        &self,
        actor: IdentityId,
        article: &ApiResponse,
        count: usize,
        age: &str,
    ) {
        for index in 0..count {
            let (previous, kind) = if index % 2 == 0 {
                ("article", "essay")
            } else {
                ("essay", "article")
            };
            sqlx::query(
                "INSERT INTO article_text_kind_changes
                     (id, article_id, previous_text_kind, text_kind, actor_id, after_revision_id,
                      created_at)
                 VALUES ($1, $2, $3, $4, $5, $6, now() - $7::interval)",
            )
            .bind(Uuid::now_v7())
            .bind(Uuid::parse_str(article.id()).unwrap())
            .bind(previous)
            .bind(kind)
            .bind(actor)
            .bind(Uuid::parse_str(article.revision_id()).unwrap())
            .bind(age)
            .execute(&self.pool)
            .await
            .unwrap();
        }
    }
}

fn text_kinds(changes: &[Value]) -> Vec<&str> {
    changes
        .iter()
        .map(|change| change["kind"].as_str().unwrap())
        .collect()
}

#[sqlx::test(migrations = "../migrations")]
async fn defaults_to_article_and_creates_with_a_kind(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;

    let plain = app.create_article(&jane, "en", "plain").await;
    assert_eq!(plain.body["text_kind"], "article");
    let essay = app
        .create_article_with(&jane, "en", "thoughts", Some("essay"))
        .await;
    assert_eq!(essay.status, StatusCode::CREATED, "{}", essay.body);
    assert_eq!(essay.body["text_kind"], "essay");

    let invalid = app
        .create_article_with(&jane, "en", "rejected", Some("poem"))
        .await;
    assert_eq!(invalid.status, StatusCode::BAD_REQUEST);
    assert_eq!(invalid.error_code(), "invalid_text_kind");
    let rejected = app.read("/api/v1/articles/en:rejected", None).await;
    assert_eq!(rejected.status, StatusCode::NOT_FOUND);

    let listed = app.get_ok("/api/v1/articles").await;
    let kinds: Vec<(&str, &str)> = listed.body["articles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|article| {
            (
                article["slug"].as_str().unwrap(),
                article["text_kind"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(kinds, [("thoughts", "essay"), ("plain", "article")]);
}

#[sqlx::test(migrations = "../migrations")]
async fn gives_existing_articles_the_kind_article(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = Uuid::now_v7();
    insert_undetermined_article(
        &app.pool,
        article,
        jane.user_id,
        "legacy",
        "Legacy",
        &document("Legacy"),
    )
    .await;

    let fetched = app.get_ok(&format!("/api/v1/articles/{article}")).await;
    assert_eq!(fetched.body["text_kind"], "article");
    let revisions = app
        .get_ok(&format!("/api/v1/articles/{article}/revisions"))
        .await;
    assert_eq!(revisions.body["text_kind"], "article");
}

#[sqlx::test(migrations = "../migrations")]
async fn changes_the_kind_without_a_revision_and_lists_it_in_the_history(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let created = app.create_article(&jane, "en", "atlas").await;
    let id = created.id().to_owned();
    let first_revision = created.revision_id().to_owned();
    let second = app
        .write(
            Method::POST,
            &format!("/api/v1/articles/{id}/revisions"),
            &jane,
            &json!({
                "base_revision_id": first_revision,
                "summary": "Update",
                "document": document("Atlas Reloaded")
            }),
        )
        .await;
    assert_eq!(second.status, StatusCode::CREATED, "{}", second.body);
    let head = second.revision_id().to_owned();
    let before = app.get_ok(&format!("/api/v1/articles/{id}")).await;
    let updated_at = before.body["revision"]["created_at"].clone();
    let listed_before = app.get_ok("/api/v1/articles").await;
    let revisions = app.revision_count(&id).await;

    let changed = app
        .change_text_kind_ok(&jane, "en:atlas", "essay", "article")
        .await;
    assert_eq!(changed.headers[CACHE_CONTROL], "no-store");
    assert_eq!(changed.body, json!({ "id": id, "text_kind": "essay" }));

    assert_eq!(app.revision_count(&id).await, revisions);
    let article = app.get_ok(&format!("/api/v1/articles/{id}")).await;
    let head_revision = app
        .get_ok(&format!("/api/v1/articles/{id}/revisions/{head}"))
        .await;
    assert_eq!(article.body["text_kind"], "essay");
    assert_eq!(article.body, head_revision.body);
    assert_eq!(article.headers[ETAG], head_revision.headers[ETAG]);
    assert_ne!(article.headers[ETAG], before.headers[ETAG]);
    let stale = app
        .read_with_tag(
            &format!("/api/v1/articles/{id}"),
            before.headers[ETAG].to_str().unwrap(),
        )
        .await;
    assert_eq!(stale.status, StatusCode::OK);
    let fresh = app
        .read_with_tag(
            &format!("/api/v1/articles/{id}"),
            article.headers[ETAG].to_str().unwrap(),
        )
        .await;
    assert_eq!(fresh.status, StatusCode::NOT_MODIFIED);
    let old_revision = app
        .get_ok(&format!("/api/v1/articles/{id}/revisions/{first_revision}"))
        .await;
    assert_eq!(old_revision.body["text_kind"], "essay");
    let revision_list = app
        .get_ok(&format!("/api/v1/articles/{id}/revisions"))
        .await;
    assert_eq!(revision_list.body["text_kind"], "essay");

    let listed = app.get_ok("/api/v1/articles").await;
    let summary = &listed.body["articles"][0];
    assert_eq!(summary["text_kind"], "essay");
    assert_eq!(
        summary["updated_at"],
        listed_before.body["articles"][0]["updated_at"]
    );
    assert_eq!(summary["revision"]["created_at"], updated_at);

    let published = app
        .write(
            Method::POST,
            &format!("/api/v1/articles/{id}/revisions"),
            &jane,
            &json!({
                "base_revision_id": head,
                "summary": "Update again",
                "document": document("Atlas Final")
            }),
        )
        .await;
    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
    assert_eq!(published.body["text_kind"], "essay");

    let history = app.history(&id, "").await;
    let changes = history.changes();
    assert_eq!(text_kinds(changes), ["text_kind"]);
    assert_eq!(changes[0]["previous_text_kind"], "article");
    assert_eq!(changes[0]["text_kind"], "essay");
    assert_eq!(changes[0]["after_revision_id"], head);
    assert_eq!(changes[0]["changed_by"]["username"], "jane");
    assert_eq!(changes[0]["changed_by"]["kind"], "user");
    assert_eq!(
        changes[0]["changed_by"]["id"],
        jane.user_id.as_uuid().to_string()
    );
    assert!(changes[0]["id"].is_string());
    assert!(changes[0]["created_at"].is_string());
}

#[sqlx::test(migrations = "../migrations")]
async fn merges_text_kind_changes_into_the_language_and_address_history(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let created = app.create_article(&jane, "en", "atlas").await;
    let id = created.id().to_owned();

    app.change_text_kind_ok(&jane, &id, "essay", "article")
        .await;
    let language = app
        .write(
            Method::PUT,
            &format!("/api/v1/articles/{id}/language"),
            &jane,
            &json!({ "language": "en-GB", "expected_language": "en" }),
        )
        .await;
    assert_eq!(language.status, StatusCode::NO_CONTENT, "{}", language.body);
    app.change_text_kind_ok(&jane, &id, "fiction", "essay")
        .await;

    let all = app.history(&id, "").await;
    assert_eq!(
        text_kinds(all.changes()),
        ["text_kind", "address", "text_kind"]
    );
    assert_eq!(all.changes()[0]["text_kind"], "fiction");
    assert_eq!(all.changes()[2]["text_kind"], "essay");

    let mut cursor = String::new();
    let mut paged = Vec::new();
    loop {
        let page = app.history(&id, &format!("?limit=1{cursor}")).await;
        paged.extend(
            text_kinds(page.changes())
                .iter()
                .map(|kind| kind.to_string()),
        );
        match page.body["next_cursor"].as_str() {
            Some(next) => cursor = format!("&cursor={next}"),
            None => break,
        }
    }
    assert_eq!(paged, ["text_kind", "address", "text_kind"]);
}

#[sqlx::test(migrations = "../migrations")]
async fn succeeds_without_an_entry_when_the_kind_is_unchanged(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let created = app
        .create_article_with(&jane, "en", "atlas", Some("essay"))
        .await;

    let same = app
        .change_text_kind_ok(&jane, "en:atlas", "essay", "fiction")
        .await;
    assert_eq!(
        same.body,
        json!({ "id": created.id(), "text_kind": "essay" })
    );
    assert_eq!(app.history_rows().await, 0);
    assert!(app.history(created.id(), "").await.changes().is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_requests_without_history(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let created = app.create_article(&jane, "en", "atlas").await;
    let path = "/api/v1/articles/en:atlas/text-kind";

    let conflict = app
        .change_text_kind(&jane, "en:atlas", "fiction", "essay")
        .await;
    assert_eq!(conflict.status, StatusCode::CONFLICT);
    assert_eq!(conflict.error_code(), "text_kind_conflict");
    assert_eq!(conflict.detail("current"), "article");

    for body in [
        json!({ "text_kind": "poem", "expected_kind": "article" }),
        json!({ "text_kind": "essay", "expected_kind": "poem" }),
        json!({ "text_kind": "Essay", "expected_kind": "article" }),
    ] {
        let invalid = app.write(Method::PUT, path, &jane, &body).await;
        assert_eq!(invalid.status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(invalid.error_code(), "invalid_text_kind", "{body}");
    }
    for body in [
        json!({ "text_kind": "essay" }),
        json!({ "expected_kind": "article" }),
        json!({ "text_kind": 3, "expected_kind": "article" }),
    ] {
        let malformed = app.write(Method::PUT, path, &jane, &body).await;
        assert_eq!(malformed.status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(malformed.error_code(), "invalid_request_body", "{body}");
    }
    let unparsable = app
        .send_raw(
            Method::PUT,
            path,
            Some(&jane),
            Some(&jane.csrf_token),
            Some("{".to_owned()),
        )
        .await;
    assert_eq!(unparsable.status, StatusCode::BAD_REQUEST);
    assert_eq!(unparsable.error_code(), "invalid_request_body");

    let missing = app
        .change_text_kind(&jane, &Uuid::now_v7().to_string(), "essay", "article")
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    let unknown_address = app
        .change_text_kind(&jane, "en:unknown", "essay", "article")
        .await;
    assert_eq!(unknown_address.status, StatusCode::NOT_FOUND);

    assert_eq!(app.history_rows().await, 0);
    let article = app
        .get_ok(&format!("/api/v1/articles/{}", created.id()))
        .await;
    assert_eq!(article.body["text_kind"], "article");
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_a_verified_session_and_csrf_token(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    app.create_article(&jane, "en", "atlas").await;
    let path = "/api/v1/articles/en:atlas/text-kind";
    let body = json!({ "text_kind": "essay", "expected_kind": "article" }).to_string();

    let anonymous = app
        .send_raw(Method::PUT, path, None, None, Some(body.clone()))
        .await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    let without_token = app
        .send_raw(Method::PUT, path, Some(&jane), None, Some(body))
        .await;
    assert_eq!(without_token.status, StatusCode::FORBIDDEN);

    app.register_account("pending").await;
    let refused = app.login("pending").await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(refused.error_code(), "email_not_verified");
    assert!(!refused.headers.contains_key(SET_COOKIE));

    assert_eq!(app.history_rows().await, 0);
    let article = app.get_ok("/api/v1/articles/en:atlas").await;
    assert_eq!(article.body["text_kind"], "article");
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_successful_changes_per_article_and_day(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let busy = app.create_article(&jane, "en", "busy").await;
    let calm = app.create_article(&jane, "en", "calm").await;
    let old = app.create_article(&jane, "en", "old").await;
    app.insert_changes(john.user_id, &busy, ARTICLE_CHANGES_PER_DAY - 1, "1 hour")
        .await;
    app.insert_changes(john.user_id, &old, ARTICLE_CHANGES_PER_DAY, "25 hours")
        .await;

    let last_allowed = app
        .change_text_kind_ok(&jane, busy.id(), "fiction", "article")
        .await;
    assert_eq!(last_allowed.body["text_kind"], "fiction");
    let rows = app.history_rows().await;

    let repeated = app
        .change_text_kind_ok(&jane, busy.id(), "fiction", "article")
        .await;
    assert_eq!(repeated.body["text_kind"], "fiction");
    assert_eq!(app.history_rows().await, rows);

    let limited = app
        .change_text_kind(&john, busy.id(), "essay", "fiction")
        .await;
    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(limited.error_code(), "rate_limited");
    assert!(limited.headers.contains_key(RETRY_AFTER));
    assert_eq!(app.history_rows().await, rows);

    app.change_text_kind_ok(&john, calm.id(), "essay", "article")
        .await;
    app.change_text_kind_ok(&john, old.id(), "curatorial", "article")
        .await;
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_successful_changes_per_account_and_day(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let mut crowded = Vec::new();
    for index in 0..ACCOUNT_CHANGES_PER_DAY / ARTICLE_CHANGES_PER_DAY - 1 {
        crowded.push(
            app.create_article(&jane, "en", &format!("crowded-{index}"))
                .await,
        );
    }
    let last = app.create_article(&jane, "en", "last").await;
    let other = app.create_article(&jane, "en", "other").await;
    for article in &crowded {
        app.insert_changes(jane.user_id, article, ARTICLE_CHANGES_PER_DAY, "1 hour")
            .await;
    }
    app.insert_changes(jane.user_id, &crowded[0], 1, "25 hours")
        .await;
    app.insert_changes(jane.user_id, &other, ARTICLE_CHANGES_PER_DAY - 1, "1 hour")
        .await;

    let last_allowed = app
        .change_text_kind_ok(&jane, last.id(), "essay", "article")
        .await;
    assert_eq!(last_allowed.body["text_kind"], "essay");
    let rows = app.history_rows().await;

    let limited = app
        .change_text_kind(&jane, other.id(), "fiction", "article")
        .await;
    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(limited.error_code(), "rate_limited");
    assert!(limited.headers.contains_key(RETRY_AFTER));
    assert_eq!(app.history_rows().await, rows);

    let same = app
        .change_text_kind_ok(&jane, last.id(), "essay", "article")
        .await;
    assert_eq!(same.body["text_kind"], "essay");
    let other_account = app
        .change_text_kind_ok(&john, other.id(), "fiction", "article")
        .await;
    assert_eq!(other_account.body["text_kind"], "fiction");
}

#[sqlx::test(migrations = "../migrations")]
async fn creates_new_article_drafts_with_a_kind(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;

    let plain = app
        .create_draft(&jane, json!({ "slug": "plain", "language": "en" }))
        .await;
    assert_eq!(plain.status, StatusCode::CREATED, "{}", plain.body);
    assert_eq!(plain.body["draft"]["text_kind"], "article");

    let created = app
        .create_draft(
            &jane,
            json!({ "slug": "story", "language": "en", "text_kind": "essay" }),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    assert_eq!(created.body["draft"]["text_kind"], "essay");
    let draft = created.body["draft"]["id"].as_str().unwrap().to_owned();

    let fetched = app
        .read(&format!("/api/v1/drafts/{draft}"), Some(&jane))
        .await;
    assert_eq!(fetched.body["draft"]["text_kind"], "essay");
    let listed = app.read("/api/v1/drafts", Some(&jane)).await;
    let kinds: Vec<&str> = listed.body["drafts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|draft| draft["text_kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["essay", "article"]);

    let saved = app
        .write(
            Method::PUT,
            &format!("/api/v1/drafts/{draft}"),
            &jane,
            &json!({ "version": 1, "document": document("Draft"), "text_kind": "fiction" }),
        )
        .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    assert_eq!(saved.body["draft"]["text_kind"], "fiction");

    let published = app.publish_draft(&jane, &draft, 2).await;
    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
    assert_eq!(published.body["text_kind"], "fiction");
    let article = app.get_ok("/api/v1/articles/en:story").await;
    assert_eq!(article.body["text_kind"], "fiction");
    assert_eq!(app.history_rows().await, 0);

    let unpublished = app
        .create_draft(&jane, json!({ "slug": "fresh", "language": "en" }))
        .await;
    let fresh = unpublished.body["draft"]["id"].as_str().unwrap().to_owned();
    let published = app.publish_draft(&jane, &fresh, 1).await;
    assert_eq!(published.body["text_kind"], "article");
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_text_kinds_in_drafts(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = app.create_article(&jane, "en", "atlas").await;

    let invalid = app
        .create_draft(&jane, json!({ "slug": "story", "text_kind": "poem" }))
        .await;
    assert_eq!(invalid.status, StatusCode::BAD_REQUEST);
    assert_eq!(invalid.error_code(), "invalid_text_kind");

    let existing = app
        .create_draft(
            &jane,
            json!({
                "article_id": article.id(),
                "base_revision_id": article.revision_id(),
                "text_kind": "essay"
            }),
        )
        .await;
    assert_eq!(existing.status, StatusCode::BAD_REQUEST);
    assert_eq!(existing.error_code(), "invalid_draft_target");

    let profile = app
        .create_draft(&jane, json!({ "kind": "profile", "text_kind": "essay" }))
        .await;
    assert_eq!(profile.status, StatusCode::BAD_REQUEST);
    assert_eq!(profile.error_code(), "invalid_draft_target");

    let edit = app
        .create_draft(
            &jane,
            json!({ "article_id": article.id(), "base_revision_id": article.revision_id() }),
        )
        .await;
    assert_eq!(edit.status, StatusCode::CREATED, "{}", edit.body);
    assert_eq!(edit.body["draft"]["text_kind"], Value::Null);
    let draft = edit.body["draft"]["id"].as_str().unwrap().to_owned();
    let saved = app
        .write(
            Method::PUT,
            &format!("/api/v1/drafts/{draft}"),
            &jane,
            &json!({ "version": 1, "document": document("Draft"), "text_kind": "essay" }),
        )
        .await;
    assert_eq!(saved.status, StatusCode::BAD_REQUEST);
    assert_eq!(saved.error_code(), "invalid_draft_target");
}

#[sqlx::test(migrations = "../migrations")]
async fn lets_translations_inherit_the_kind_of_their_source(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let bob = app.sign_in("bob").await;
    let source = app
        .create_article_with(&jane, "en", "atlas", Some("essay"))
        .await;
    let revision = source.revision_id().to_owned();

    let inheriting = app
        .create_draft(
            &bob,
            json!({
                "translation_source_revision_id": revision,
                "slug": "atlas-de",
                "language": "de"
            }),
        )
        .await;
    assert_eq!(
        inheriting.status,
        StatusCode::CREATED,
        "{}",
        inheriting.body
    );
    assert_eq!(inheriting.body["draft"]["text_kind"], "essay");
    let inheriting = inheriting.body["draft"]["id"].as_str().unwrap().to_owned();

    let explicit = app
        .create_draft(
            &bob,
            json!({
                "translation_source_revision_id": revision,
                "slug": "atlas-fr",
                "language": "fr",
                "text_kind": "fiction"
            }),
        )
        .await;
    assert_eq!(explicit.status, StatusCode::CREATED, "{}", explicit.body);
    assert_eq!(explicit.body["draft"]["text_kind"], "fiction");
    let explicit = explicit.body["draft"]["id"].as_str().unwrap().to_owned();

    app.change_text_kind_ok(&jane, "en:atlas", "curatorial", "essay")
        .await;
    let fetched = app
        .read(&format!("/api/v1/drafts/{inheriting}"), Some(&bob))
        .await;
    assert_eq!(fetched.body["draft"]["text_kind"], "curatorial");

    let german = app.publish_draft(&bob, &inheriting, 1).await;
    assert_eq!(german.status, StatusCode::CREATED, "{}", german.body);
    assert_eq!(german.body["text_kind"], "curatorial");
    let french = app.publish_draft(&bob, &explicit, 1).await;
    assert_eq!(french.status, StatusCode::CREATED, "{}", french.body);
    assert_eq!(french.body["text_kind"], "fiction");

    let source_now = app.get_ok("/api/v1/articles/en:atlas").await;
    assert_eq!(source_now.body["text_kind"], "curatorial");
    assert_eq!(app.history_rows().await, 1);
    let replay = app.publish_draft(&bob, &inheriting, 1).await;
    assert_eq!(replay.status, StatusCode::CREATED, "{}", replay.body);
    assert_eq!(replay.body["text_kind"], "curatorial");
}
