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
const SINGLE_READ_MEMORY_BYTES: u64 = 128 * 1024;
const VALIDITY: Duration = Duration::from_secs(3600);
const SECRET: &str = "Secret sentence about a private person.";
const OWN_DOCUMENT: &str = "/api/v1/account/profile/document";

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";
const INTRO: &str = "00000000-0000-7000-8000-000000000003";
const PARAGRAPH: &str = "00000000-0000-7000-8000-000000000004";
const FRESH_NODE: &str = "00000000-0000-7000-8000-0000000000dd";
const FRESH_HEADING: &str = "00000000-0000-7000-8000-0000000000ee";
const FRESH_ROOT: &str = "00000000-0000-7000-8000-0000000000ff";
const FRESH_BLOCK: &str = "00000000-0000-7000-8000-0000000000cc";

fn profile_document(title: &str, body: &str) -> Value {
    profile_document_with_block(title, body, PARAGRAPH)
}

fn profile_document_with_block(title: &str, body: &str, block: &str) -> Value {
    json!({
        "schema": 1,
        "root": ROOT,
        "nodes": {
            ROOT: { "type": "profile", "children": [HEADING, INTRO] },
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

fn fresh_document() -> Value {
    let text = profile_document_with_block("Jane", "New text.", FRESH_BLOCK)
        .to_string()
        .replace(INTRO, FRESH_NODE)
        .replace(HEADING, FRESH_HEADING)
        .replace(ROOT, FRESH_ROOT);
    serde_json::from_str(&text).unwrap()
}

fn paragraph_id(document: &Value) -> String {
    let nodes = document["nodes"].as_object().unwrap();
    nodes.values().find(|node| node["type"] == "text").unwrap()["blocks"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn request(id: Uuid, username: &str, targets: &Value) -> Value {
    json!({
        "id": id,
        "category": "privacy",
        "case_reference": "T-2027-004",
        "dry_run": true,
        "subject": { "type": "profile", "username": username },
        "targets": targets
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

impl TestApp {
    fn new(pool: PgPool) -> Self {
        Self::build(pool, true)
    }

    fn without_register(pool: PgPool) -> Self {
        Self::build(pool, false)
    }

    fn build(pool: PgPool, configured: bool) -> Self {
        let sessions = SessionConfig {
            login_rate_limit_requests: UNLIMITED_REQUESTS,
            login_identifier_limit: UNLIMITED_REQUESTS,
            ..SessionConfig::default()
        };
        let register_directory = tempfile::tempdir().unwrap();
        let register = RedactionRegister::local(register_directory.path(), VALIDITY).unwrap();
        let state = AppState::new(
            pool.clone(),
            &RegistrationConfig::default(),
            &EmailVerificationConfig::default(),
            &sessions,
            &ArticleConfig::default(),
            TrustedProxies::default(),
            None,
        )
        .with_document_reads(Arc::new(DocumentReads::new(
            NonZeroU64::new(SINGLE_READ_MEMORY_BYTES).unwrap(),
        )));
        let state = if configured {
            state.with_redaction_register(Arc::new(register))
        } else {
            state
        };
        Self {
            router: build_router(state),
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
}

impl TestApp {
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
        let response = self.redact(session, request).await;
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

    async fn publish_profile(
        &self,
        session: &Session,
        base: Option<&str>,
        document: &Value,
    ) -> ApiResponse {
        let mut body = json!({ "kind": "profile", "document": document });
        if let Some(base) = base {
            body["base_revision_id"] = json!(base);
        }
        let created = self
            .send(Method::POST, "/api/v1/drafts", Some(session), Some(&body))
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
        let draft = created.body["draft"]["id"].as_str().unwrap();
        self.send(
            Method::POST,
            &format!("/api/v1/drafts/{draft}/publish"),
            Some(session),
            Some(&json!({ "version": 1 })),
        )
        .await
    }

    async fn own_document(&self, session: &Session) -> ApiResponse {
        self.send(Method::GET, OWN_DOCUMENT, Some(session), None)
            .await
    }

    async fn public_document(&self, username: &str) -> ApiResponse {
        self.send(
            Method::GET,
            &format!("/api/v1/users/{username}/document"),
            None,
            None,
        )
        .await
    }

    async fn profile_version(&self, session: &Session) -> i64 {
        sqlx::query_scalar("SELECT version FROM profiles WHERE identity_id = $1")
            .bind(session.user_id)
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

    async fn fixture(&self, username: &str) -> (Session, Session, String) {
        let admin = self
            .sign_in_administrator(&format!("admin_{username}"))
            .await;
        let owner = self.sign_in(username).await;
        let published = self
            .publish_profile(&owner, None, &profile_document("Jane", SECRET))
            .await;
        assert_eq!(published.status, StatusCode::OK, "{}", published.body);
        let revision = published.body["profile_document"]["revision_id"]
            .as_str()
            .unwrap()
            .to_owned();
        (admin, owner, revision)
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn previews_without_changing_anything(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner, revision) = app.fixture("jane").await;
    let targets = json!({ "elements": [PARAGRAPH], "biography": true });
    let before = app.profile_version(&owner).await;

    let preview = app
        .redact(&admin, &request(Uuid::now_v7(), "jane", &targets))
        .await;

    assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
    assert_eq!(preview.headers[CACHE_CONTROL], "no-store");
    assert_eq!(preview.body["document"]["revision_id"], revision);
    assert_eq!(preview.body["document"]["treatment"], "redacted");
    assert_eq!(preview.body["document"]["elements"][0]["id"], PARAGRAPH);
    assert_eq!(preview.body["biography"], true);
    assert_eq!(app.count("redactions").await, 0);
    assert_eq!(app.profile_version(&owner).await, before);
    let public = app.public_document("jane").await;
    assert!(public.body.to_string().contains("Secret"));
}

#[sqlx::test(migrations = "../migrations")]
async fn redacts_elements_and_rotates_the_revision(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner, revision) = app.fixture("jane").await;
    let version = app.profile_version(&owner).await;
    let targets = json!({ "elements": [PARAGRAPH] });

    let response = app
        .execute(&admin, &request(Uuid::now_v7(), "jane", &targets))
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["affected"]["document_redacted"], true);
    assert_eq!(response.body["affected"]["document_withdrawn"], false);
    assert_eq!(response.body["register"], "written");
    let own = app.own_document(&owner).await;
    assert!(!own.body.to_string().contains("Secret"));
    assert_ne!(own.body["profile_document"]["revision_id"], revision);
    assert_eq!(own.body["profile_document"]["visibility"], "public");
    assert_ne!(
        paragraph_id(&own.body["profile_document"]["document"]),
        PARAGRAPH
    );
    let public = app.public_document("jane").await;
    assert!(!public.body.to_string().contains("Secret"));
    assert_eq!(app.profile_version(&owner).await, version + 1);
    assert_eq!(app.count("redacted_elements").await, 1);
    assert_eq!(app.count("redaction_revisions").await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn conflicts_stale_publications_and_rejects_retired_ids(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner, revision) = app.fixture("jane").await;
    let targets = json!({ "elements": [PARAGRAPH] });
    app.execute(&admin, &request(Uuid::now_v7(), "jane", &targets))
        .await;

    let head = app.own_document(&owner).await.body["profile_document"]["revision_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let draft = app
        .send(
            Method::POST,
            "/api/v1/drafts",
            Some(&owner),
            Some(&json!({
                "kind": "profile",
                "base_revision_id": head,
                "document": profile_document("Jane", SECRET)
            })),
        )
        .await;
    assert_eq!(draft.status, StatusCode::CONFLICT);
    assert_eq!(draft.error_code(), "redacted_content");
    assert!(!draft.body.to_string().contains(PARAGRAPH));
    let stale = app
        .publish_profile(&owner, Some(&revision), &fresh_document())
        .await;
    assert_eq!(stale.status, StatusCode::CONFLICT);
    assert_eq!(stale.error_code(), "revision_conflict");
}

#[sqlx::test(migrations = "../migrations")]
async fn resets_biography_and_display_name_and_bumps_the_version(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner, _) = app.fixture("jane").await;
    let patched = app
        .send(
            Method::PATCH,
            "/api/v1/account/profile",
            Some(&owner),
            Some(&json!({ "version": 1, "display_name": "Secret Name", "biography": SECRET })),
        )
        .await;
    assert_eq!(patched.status, StatusCode::OK, "{}", patched.body);
    let targets = json!({ "biography": true, "display_name": true });

    let response = app
        .execute(&admin, &request(Uuid::now_v7(), "jane", &targets))
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["affected"]["biography_reset"], true);
    assert_eq!(response.body["affected"]["display_name_reset"], true);
    let public = app
        .send(Method::GET, "/api/v1/users/jane", None, None)
        .await;
    assert_eq!(public.body["user"]["display_name"], "jane");
    assert_eq!(public.body["user"]["biography"], "");
    assert!(!public.body.to_string().contains("Secret"));
    assert_eq!(app.profile_version(&owner).await, 3);
    let stale = app
        .send(
            Method::PATCH,
            "/api/v1/account/profile",
            Some(&owner),
            Some(&json!({ "version": 2, "biography": "Again" })),
        )
        .await;
    assert_eq!(stale.status, StatusCode::CONFLICT);
    assert_eq!(stale.error_code(), "profile_conflict");
    let own = app.own_document(&owner).await;
    assert_ne!(own.body["profile_document"]["revision_id"], Value::Null);
}

#[sqlx::test(migrations = "../migrations")]
async fn withdraws_the_document_and_keeps_it_private(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner, revision) = app.fixture("jane").await;
    let targets = json!({ "withdraw_document": true });

    let response = app
        .execute(&admin, &request(Uuid::now_v7(), "jane", &targets))
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["affected"]["document_withdrawn"], true);
    assert_eq!(response.body["affected"]["document_redacted"], false);
    assert_eq!(
        app.public_document("jane").await.status,
        StatusCode::NOT_FOUND
    );
    let own = app.own_document(&owner).await;
    assert_eq!(own.body["profile_document"]["visibility"], "private");
    assert_ne!(own.body["profile_document"]["revision_id"], revision);
    assert!(own.body.to_string().contains("Secret"));
}

#[sqlx::test(migrations = "../migrations")]
async fn rewrites_the_profile_draft_and_moves_its_base(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner, _) = app.fixture("jane").await;
    let head = app.own_document(&owner).await.body["profile_document"]["revision_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let created = app
        .send(
            Method::POST,
            "/api/v1/drafts",
            Some(&owner),
            Some(&json!({
                "kind": "profile",
                "base_revision_id": head,
                "document": profile_document("Jane", SECRET)
            })),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let draft = created.body["draft"]["id"].as_str().unwrap().to_owned();
    let targets = json!({ "elements": [PARAGRAPH] });

    let response = app
        .execute(&admin, &request(Uuid::now_v7(), "jane", &targets))
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["affected"]["drafts"], 1);
    let stored = app
        .send(
            Method::GET,
            &format!("/api/v1/drafts/{draft}"),
            Some(&owner),
            None,
        )
        .await;
    assert_eq!(stored.body["draft"]["version"], 2);
    assert!(stored.body["draft"]["redacted_at"].is_string());
    assert!(!stored.body.to_string().contains("Secret"));
    let new_head = app.own_document(&owner).await.body["profile_document"]["revision_id"].clone();
    assert_eq!(stored.body["draft"]["base_revision_id"], new_head);

    let stale = app
        .send(
            Method::PUT,
            &format!("/api/v1/drafts/{draft}"),
            Some(&owner),
            Some(&json!({ "version": 1, "document": profile_document("Jane", SECRET) })),
        )
        .await;
    assert_eq!(stale.status, StatusCode::CONFLICT);
    assert_eq!(stale.body["error"]["details"]["reason"], "redaction");

    let published = app
        .send(
            Method::POST,
            &format!("/api/v1/drafts/{draft}/publish"),
            Some(&owner),
            Some(&json!({ "version": 2 })),
        )
        .await;
    assert_eq!(published.status, StatusCode::OK, "{}", published.body);
    assert!(!published.body.to_string().contains("Secret"));
}

#[sqlx::test(migrations = "../migrations")]
async fn heals_a_stale_profile_draft_without_a_current_document(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner, _) = app.fixture("jane").await;
    let targets = json!({ "elements": [PARAGRAPH] });
    let response = app
        .execute(&admin, &request(Uuid::now_v7(), "jane", &targets))
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let created = app
        .send(
            Method::POST,
            "/api/v1/drafts",
            Some(&owner),
            Some(&json!({ "kind": "profile", "document": fresh_document() })),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let draft = created.body["draft"]["id"].as_str().unwrap().to_owned();
    sqlx::query("UPDATE document_drafts SET document = $2 WHERE id = $1")
        .bind(Uuid::parse_str(&draft).unwrap())
        .bind(profile_document("Jane", SECRET))
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM profile_documents WHERE identity_id = $1")
        .bind(owner.user_id)
        .execute(&app.pool)
        .await
        .unwrap();

    let saved = app
        .send(
            Method::PUT,
            &format!("/api/v1/drafts/{draft}"),
            Some(&owner),
            Some(&json!({ "version": 1, "document": fresh_document() })),
        )
        .await;

    assert_eq!(saved.status, StatusCode::CONFLICT, "{}", saved.body);
    assert_eq!(saved.body["error"]["details"]["reason"], "redaction");
    let stored: Value = sqlx::query_scalar("SELECT document FROM document_drafts WHERE id = $1")
        .bind(Uuid::parse_str(&draft).unwrap())
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert!(!stored.to_string().contains("Secret"));
    assert!(!stored.to_string().contains(PARAGRAPH));
}

#[sqlx::test(migrations = "../migrations")]
async fn orders_profile_redaction_times_after_earlier_redactions(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner, _) = app.fixture("jane").await;
    sqlx::query(
        "INSERT INTO redactions
             (id, actor_id, category, case_reference, subject_type, subject_id, targets, affected,
              created_at)
         VALUES ($1, $2, 'privacy', 'T-0', 'profile', $3, '{}'::jsonb, '{}'::jsonb,
                 now() + interval '1 hour')",
    )
    .bind(Uuid::now_v7())
    .bind(admin.user_id.as_uuid())
    .bind(owner.user_id.as_uuid())
    .execute(&app.pool)
    .await
    .unwrap();
    let id = Uuid::now_v7();
    let targets = json!({ "elements": [PARAGRAPH] });

    let response = app.execute(&admin, &request(id, "jane", &targets)).await;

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
async fn omits_digests_and_media_of_a_private_profile_document(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner, _) = app.fixture("jane").await;
    let targets = json!({ "elements": [PARAGRAPH] });
    let public = app
        .redact(&admin, &request(Uuid::now_v7(), "jane", &targets))
        .await;
    assert_eq!(public.body["document"]["elements"][0]["id"], PARAGRAPH);
    let digest = public.body["dry_run_digest"].clone();
    sqlx::query("UPDATE profile_documents SET visibility = 'private' WHERE identity_id = $1")
        .bind(owner.user_id)
        .execute(&app.pool)
        .await
        .unwrap();

    let private = app
        .redact(&admin, &request(Uuid::now_v7(), "jane", &targets))
        .await;

    assert_eq!(private.status, StatusCode::OK, "{}", private.body);
    assert_eq!(private.body["document"]["visibility"], "private");
    assert_eq!(private.body["document"]["elements"], json!([]));
    assert_eq!(private.body["media_ids"], json!([]));
    assert_eq!(private.body["dry_run_digest"], digest);
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_open_copies_in_other_public_profiles(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, _, _) = app.fixture("jane").await;
    let other = app.sign_in("john").await;
    let published = app
        .publish_profile(&other, None, &profile_document("John", SECRET))
        .await;
    assert_eq!(published.status, StatusCode::OK, "{}", published.body);
    let targets = json!({ "elements": [PARAGRAPH] });

    let preview = app
        .redact(&admin, &request(Uuid::now_v7(), "jane", &targets))
        .await;
    assert_eq!(
        preview.body["open_copies"]["profiles"],
        json!([other.user_id])
    );
    let response = app
        .execute(&admin, &request(Uuid::now_v7(), "jane", &targets))
        .await;

    assert_eq!(
        response.body["open_copies"]["profiles"],
        json!([other.user_id])
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_confirmation_and_answers_repeated_requests(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, _, _) = app.fixture("jane").await;
    let id = Uuid::now_v7();
    let targets = json!({ "elements": [PARAGRAPH] });
    let mut unconfirmed = request(id, "jane", &targets);
    unconfirmed["dry_run"] = json!(false);

    let missing = app.redact(&admin, &unconfirmed).await;
    assert_eq!(missing.status, StatusCode::BAD_REQUEST);
    assert_eq!(missing.error_code(), "confirmation_required");
    let mut wrong = unconfirmed.clone();
    wrong["confirm_irreversible"] = json!(true);
    wrong["dry_run_digest"] = json!("0".repeat(64));
    let changed = app.redact(&admin, &wrong).await;
    assert_eq!(changed.status, StatusCode::CONFLICT);
    assert_eq!(changed.error_code(), "redaction_changed");

    let first = app.execute(&admin, &request(id, "jane", &targets)).await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.body);
    let mut again = request(id, "jane", &targets);
    again["dry_run"] = json!(false);
    let replay = app.redact(&admin, &again).await;
    assert_eq!(replay.status, StatusCode::OK, "{}", replay.body);
    assert_eq!(replay.body["affected"], first.body["affected"]);
    assert_eq!(app.count("redactions").await, 1);
    let other_targets = json!({ "biography": true });
    let conflicting = app
        .redact(&admin, &{
            let mut body = request(id, "jane", &other_targets);
            body["dry_run"] = json!(false);
            body
        })
        .await;
    assert_eq!(conflicting.status, StatusCode::CONFLICT);
    assert_eq!(conflicting.error_code(), "redaction_id_conflict");
}

#[sqlx::test(migrations = "../migrations")]
async fn reports_missing_subjects_targets_and_permissions(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("operator").await;
    let jane = app.sign_in("jane").await;

    let unknown = app
        .redact(
            &admin,
            &request(Uuid::now_v7(), "nobody", &json!({ "biography": true })),
        )
        .await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    let no_document = app
        .redact(
            &admin,
            &request(Uuid::now_v7(), "jane", &json!({ "elements": [PARAGRAPH] })),
        )
        .await;
    assert_eq!(no_document.status, StatusCode::CONFLICT);
    assert_eq!(no_document.error_code(), "redaction_target_not_found");
    let no_withdraw = app
        .redact(
            &admin,
            &request(
                Uuid::now_v7(),
                "jane",
                &json!({ "withdraw_document": true }),
            ),
        )
        .await;
    assert_eq!(no_withdraw.error_code(), "redaction_target_not_found");
    let empty = app
        .redact(&admin, &request(Uuid::now_v7(), "jane", &json!({})))
        .await;
    assert_eq!(empty.status, StatusCode::BAD_REQUEST);
    assert_eq!(empty.error_code(), "invalid_redaction");
    let denied = app
        .redact(
            &jane,
            &request(Uuid::now_v7(), "jane", &json!({ "biography": true })),
        )
        .await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    assert_eq!(denied.error_code(), "permission_denied");
    assert_eq!(app.count("redactions").await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn audits_without_content_and_lists_the_redaction(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner, _) = app.fixture("jane").await;
    let id = Uuid::now_v7();
    let targets = json!({ "elements": [PARAGRAPH], "biography": true });

    app.execute(&admin, &request(id, "jane", &targets)).await;

    let details: Value = sqlx::query_scalar(
        "SELECT details FROM audit_log_entries WHERE action = 'content.redacted'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(details["subject"]["type"], "profile");
    assert_eq!(details["subject"]["id"], json!(owner.user_id));
    assert_eq!(details["category"], "privacy");
    assert_eq!(details["case_reference"], "T-2027-004");
    assert_eq!(details["confirm_irreversible"], true);
    assert!(!details.to_string().contains("Secret"));
    let stored: (Value, Value) =
        sqlx::query_as("SELECT targets, affected FROM redactions WHERE id = $1")
            .bind(id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert!(!stored.0.to_string().contains("Secret"));
    assert!(!stored.1.to_string().contains("Secret"));
    let listed = app
        .send(Method::GET, "/api/v1/redactions", Some(&admin), None)
        .await;
    assert_eq!(listed.body["redactions"][0]["subject"]["type"], "profile");
    assert_eq!(listed.body["redactions"][0]["register"], "written");
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_article_redactions_working_next_to_profiles(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, _, _) = app.fixture("jane").await;
    let rejected = app
        .redact(
            &admin,
            &json!({
                "id": Uuid::now_v7(),
                "category": "privacy",
                "case_reference": "T-1",
                "dry_run": true,
                "subject": { "type": "profile" },
                "targets": { "biography": true }
            }),
        )
        .await;
    assert_eq!(rejected.status, StatusCode::BAD_REQUEST);
    assert_eq!(rejected.error_code(), "invalid_redaction");
    let unknown_type = app
        .redact(
            &admin,
            &json!({
                "id": Uuid::now_v7(),
                "category": "privacy",
                "case_reference": "T-1",
                "dry_run": true,
                "subject": { "type": "organisation" },
                "targets": {}
            }),
        )
        .await;
    assert_eq!(unknown_type.error_code(), "invalid_redaction");
}

#[sqlx::test(migrations = "../migrations")]
async fn refuses_a_profile_execution_without_a_register(pool: PgPool) {
    let app = TestApp::without_register(pool);
    let (admin, owner, _) = app.fixture("jane").await;
    let targets = json!({ "elements": [PARAGRAPH], "biography": true });
    let body = request(Uuid::now_v7(), "jane", &targets);
    let digest = app.dry_run_digest(&admin, &body).await;
    let mut execution = body.clone();
    execution["dry_run"] = json!(false);
    execution["confirm_irreversible"] = json!(true);
    execution["dry_run_digest"] = json!(digest);
    let version = app.profile_version(&owner).await;

    let response = app.redact(&admin, &execution).await;

    assert_eq!(response.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(response.error_code(), "redaction_register_unavailable");
    assert_eq!(app.count("redactions").await, 0);
    assert_eq!(app.profile_version(&owner).await, version);
    let own = app.own_document(&owner).await;
    assert!(own.body.to_string().contains("Secret"));
}
