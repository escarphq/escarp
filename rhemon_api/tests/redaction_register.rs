// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

#[path = "redaction_register/addresses.rs"]
mod addresses;
#[path = "redaction_register/backgrounds.rs"]
mod backgrounds;
#[path = "redaction_register/comments.rs"]
mod comments;
#[path = "redaction_register/connectors.rs"]
mod connectors;
#[path = "redaction_register/names.rs"]
mod names;
#[path = "redaction_register/presentation.rs"]
mod presentation;
#[path = "redaction_register/replay.rs"]
mod replay;
#[path = "redaction_register/support.rs"]
mod support;
#[path = "common/undetermined_articles.rs"]
mod undetermined_articles;
#[path = "redaction_register/verification.rs"]
mod verification;

use std::{net::SocketAddr, num::NonZeroUsize, sync::Arc, time::Duration};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{
        HeaderMap, Method, Request, StatusCode,
        header::{CONTENT_TYPE, COOKIE, SET_COOKIE},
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
    redactions::{
        EntryKind, EntryRef, EntryWrite, InitRegisterError, RedactionRegister, RegisterCheckError,
        ReplayError, ReplayReport, check_redaction_case, check_redaction_register,
        deliver_due_entries, init_redaction_register, reapply_redactions,
    },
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
const SECRET: &str = "Secret sentence about a private person.";

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";
const INTRO: &str = "00000000-0000-7000-8000-000000000003";
const PARAGRAPH: &str = "00000000-0000-7000-8000-000000000004";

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

fn profile_document(title: &str, body: &str) -> Value {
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
    register: Arc<RedactionRegister>,
    register_directory: tempfile::TempDir,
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
        let register = Arc::new(register);
        let state = AppState::new(
            pool.clone(),
            &RegistrationConfig::default(),
            &EmailVerificationConfig::default(),
            &sessions,
            &ArticleConfig::default(),
            TrustedProxies::default(),
            None,
        );
        let state = if configured {
            state.with_redaction_register(Arc::clone(&register))
        } else {
            state
        };
        Self {
            router: build_router(state),
            pool,
            register,
            register_directory,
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

const CASE: &str = "T-2027-004";
const DEFAULT_SNAPSHOT: &str = "bak";
const REPLACED_TABLES: [&str; 10] = [
    "redaction_cleared_fields",
    "redaction_markers",
    "redacted_elements",
    "redaction_revisions",
    "redactions",
    "redaction_register_outbox",
    "redaction_outstanding",
    "article_address_changes",
    "article_addresses",
    "comment_removal_events",
];
const UPDATED_TABLES: [&str; 7] = [
    "article_comments",
    "article_revisions",
    "articles",
    "document_drafts",
    "media",
    "profile_documents",
    "profiles",
];

fn entry_of(id: Uuid) -> EntryRef {
    EntryRef {
        kind: EntryKind::Redaction,
        id,
    }
}

fn removal_of(id: Uuid) -> EntryRef {
    EntryRef {
        kind: EntryKind::MediaRemoval,
        id,
    }
}

impl TestApp {
    async fn initialize_register(&self, actor: &str) -> Uuid {
        init_redaction_register(&self.pool, Some(&self.register), Some(actor), true)
            .await
            .unwrap()
            .register_id
    }

    async fn snapshot(&self) {
        self.snapshot_as(DEFAULT_SNAPSHOT).await;
    }

    async fn restore(&self, keep_identity: bool) {
        self.restore_from(DEFAULT_SNAPSHOT, keep_identity).await;
    }

    async fn snapshot_as(&self, name: &str) {
        for table in REPLACED_TABLES.iter().chain(&UPDATED_TABLES) {
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "CREATE TABLE {name}_{table} AS TABLE {table}"
            )))
            .execute(&self.pool)
            .await
            .unwrap();
        }
    }

    async fn restore_from(&self, name: &str, keep_identity: bool) {
        let mut connection = self.pool.acquire().await.unwrap();
        let mut statements = vec!["SET session_replication_role = replica".to_owned()];
        for table in REPLACED_TABLES {
            statements.push(format!("DELETE FROM {table}"));
            statements.push(format!("INSERT INTO {table} SELECT * FROM {name}_{table}"));
        }
        statements.extend(
            [
                "UPDATE article_revisions AS r SET document = b.document, summary = b.summary,
                     summary_redacted = b.summary_redacted, redacted_at = b.redacted_at
                 FROM bak_article_revisions AS b WHERE b.id = r.id",
                "DELETE FROM article_revisions WHERE id NOT IN (SELECT id FROM bak_article_revisions)",
                "UPDATE articles AS a SET title = b.title, title_redacted = b.title_redacted,
                     head_revision_id = b.head_revision_id, language = b.language, slug = b.slug
                 FROM bak_articles AS b WHERE b.id = a.id",
                "UPDATE document_drafts AS d SET document = b.document, title = b.title,
                     document_bytes = b.document_bytes, version = b.version,
                     redaction_generation = b.redaction_generation
                 FROM bak_document_drafts AS b WHERE b.id = d.id",
                "UPDATE media AS m SET status = b.status, removal_reason = b.removal_reason,
                     removed_at = b.removed_at, byte_size = b.byte_size
                 FROM bak_media AS b WHERE b.id = m.id",
                "DELETE FROM media WHERE id NOT IN (SELECT id FROM bak_media)",
                "UPDATE article_comments AS c SET body = b.body, version = b.version,
                     edited_at = b.edited_at, deletion = b.deletion, deleted_at = b.deleted_at
                 FROM bak_article_comments AS b WHERE b.id = c.id",
                "DELETE FROM article_comments WHERE id NOT IN (SELECT id FROM bak_article_comments)",
                "UPDATE profile_documents AS d SET document = b.document,
                     revision_id = b.revision_id, visibility = b.visibility,
                     published_at = b.published_at,
                     visibility_changed_at = b.visibility_changed_at
                 FROM bak_profile_documents AS b WHERE b.identity_id = d.identity_id",
                "UPDATE profiles AS p SET biography = b.biography, display_name = b.display_name,
                     version = b.version, updated_at = b.updated_at
                 FROM bak_profiles AS b WHERE b.identity_id = p.identity_id",
            ]
            .map(|statement| statement.replace("bak_", &format!("{name}_"))),
        );
        if !keep_identity {
            statements.push("DELETE FROM redaction_register_identity".to_owned());
        }
        statements.push("SET session_replication_role = DEFAULT".to_owned());
        for statement in statements {
            sqlx::query(sqlx::AssertSqlSafe(statement))
                .execute(&mut *connection)
                .await
                .unwrap();
        }
    }

    async fn publish_profile(&self, owner: &Session, document: &Value) {
        let created = self
            .send(
                Method::POST,
                "/api/v1/drafts",
                Some(owner),
                Some(&json!({ "kind": "profile", "document": document })),
            )
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
        let draft = created.body["draft"]["id"].as_str().unwrap();
        let published = self
            .send(
                Method::POST,
                &format!("/api/v1/drafts/{draft}/publish"),
                Some(owner),
                Some(&json!({ "version": 1 })),
            )
            .await;
        assert_eq!(published.status, StatusCode::OK, "{}", published.body);
    }

    async fn profile_state(&self, owner: &Session) -> (String, String, String, Value) {
        sqlx::query_as(
            "SELECT profiles.biography, profiles.display_name, profile_documents.visibility,
                    profile_documents.document
             FROM profiles JOIN profile_documents USING (identity_id)
             WHERE profiles.identity_id = $1",
        )
        .bind(owner.user_id)
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }

    async fn try_replay(&self, actor: Option<&str>) -> Result<ReplayReport, ReplayError> {
        reapply_redactions(&self.pool, &self.register, &DocumentReads::default(), actor).await
    }

    async fn replay(&self, actor: &str) -> ReplayReport {
        self.try_replay(Some(actor)).await.unwrap()
    }

    async fn check(&self) -> Result<(), RegisterCheckError> {
        check_redaction_register(&self.pool, Some(&self.register)).await
    }

    async fn written(&self, kind: &str, id: Uuid) -> bool {
        sqlx::query_scalar(
            "SELECT written_at IS NOT NULL FROM redaction_register_outbox
             WHERE kind = $1 AND entry_id = $2",
        )
        .bind(kind)
        .bind(id)
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }

    async fn insert_media(&self, owner: &Session, status: &str) -> Uuid {
        let media = Uuid::now_v7();
        if status == "uploading" {
            sqlx::query("INSERT INTO media (id, owner_id, status, byte_size) VALUES ($1, $2, 'uploading', 100)")
                .bind(media)
                .bind(owner.user_id.as_uuid())
                .execute(&self.pool)
                .await
                .unwrap();
            return media;
        }
        let mut sha256 = media.as_bytes().to_vec();
        sha256.extend_from_slice(media.as_bytes());
        sqlx::query(
            "INSERT INTO media_blobs (sha256, byte_size, generation)
             VALUES ($1, 100, gen_random_uuid())",
        )
        .bind(&sha256)
        .execute(&self.pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO media
                 (id, owner_id, status, content_type, byte_size, sha256, width, height,
                  license, released_at)
             VALUES ($1, $2, 'ready', 'image/png', 100, $3, 10, 10, 'CC0-1.0', now())",
        )
        .bind(media)
        .bind(owner.user_id.as_uuid())
        .bind(&sha256)
        .execute(&self.pool)
        .await
        .unwrap();
        media
    }

    async fn remove_media(&self, admin: &Session, media: Uuid) -> ApiResponse {
        self.send(
            Method::POST,
            &format!("/api/v1/media/{media}/removal"),
            Some(admin),
            Some(&json!({ "reason": "privacy" })),
        )
        .await
    }

    fn register_file(&self, name: &str) -> std::path::PathBuf {
        self.register_directory
            .path()
            .join("redaction-register")
            .join(name)
    }

    async fn media_status(&self, media: Uuid) -> (String, i64) {
        sqlx::query_as("SELECT status, byte_size FROM media WHERE id = $1")
            .bind(media)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn writes_the_entry_before_responding_and_accepts_an_identical_rewrite(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("write").await;
    let id = Uuid::now_v7();

    let response = app
        .execute(
            &fixture.admin,
            &request(id, &fixture.article, &paragraph_targets(&fixture)),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["register"], "written");
    assert!(app.written("redaction", id).await);
    let bytes = app
        .register
        .read_entry(entry_of(id))
        .await
        .unwrap()
        .unwrap();
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(text.contains(CASE));
    assert!(!text.contains("Secret"));
    assert_eq!(
        app.register.put_entry(entry_of(id), bytes).await.unwrap(),
        EntryWrite::Identical
    );
    assert_eq!(
        app.register
            .put_entry(entry_of(id), "{}".into())
            .await
            .unwrap(),
        EntryWrite::Different
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_the_row_pending_on_a_conflicting_object_and_retries(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("conflict").await;
    let id = Uuid::now_v7();
    std::fs::create_dir_all(app.register_file("")).unwrap();
    std::fs::write(app.register_file(&format!("{id}.json")), "{}").unwrap();

    let response = app
        .execute(
            &fixture.admin,
            &request(id, &fixture.article, &paragraph_targets(&fixture)),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(response.body["register"], "pending");
    assert!(!app.written("redaction", id).await);
    let listing = app
        .send(
            Method::GET,
            "/api/v1/redactions",
            Some(&fixture.admin),
            None,
        )
        .await;
    assert_eq!(listing.body["redactions"][0]["register"], "pending");

    std::fs::remove_file(app.register_file(&format!("{id}.json"))).unwrap();
    assert_eq!(
        deliver_due_entries(&app.pool, &app.register).await.unwrap(),
        0
    );
    sqlx::query("UPDATE redaction_register_outbox SET available_at = now()")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(
        deliver_due_entries(&app.pool, &app.register).await.unwrap(),
        1
    );
    assert!(app.written("redaction", id).await);
    assert!(app.register_file(&format!("{id}.json")).exists());
}

#[sqlx::test(migrations = "../migrations")]
async fn refuses_execution_without_a_register_but_allows_dry_runs(pool: PgPool) {
    let app = TestApp::without_register(pool);
    let fixture = app.fixture("none").await;
    let body = request(
        Uuid::now_v7(),
        &fixture.article,
        &paragraph_targets(&fixture),
    );

    let digest = app.dry_run_digest(&fixture.admin, &body).await;
    let mut execution = body.clone();
    execution["dry_run"] = json!(false);
    execution["confirm_irreversible"] = json!(true);
    execution["dry_run_digest"] = json!(digest);
    let response = app.redact(&fixture.admin, &execution).await;

    assert_eq!(response.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(response.error_code(), "redaction_register_unavailable");
    assert_eq!(app.count("redactions").await, 0);
    let media = app.insert_media(&fixture.admin, "ready").await;
    let removal = app.remove_media(&fixture.admin, media).await;
    assert_eq!(removal.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(app.media_status(media).await.0, "ready");
}

#[sqlx::test(migrations = "../migrations")]
async fn initializes_the_register_once_and_checks_the_identity(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("operator").await;

    assert!(matches!(
        app.check().await,
        Err(RegisterCheckError::NotInitialized)
    ));
    assert!(matches!(
        check_redaction_register(&app.pool, Some(&app.register)).await,
        Err(RegisterCheckError::NotInitialized)
    ));
    assert!(matches!(
        init_redaction_register(&app.pool, Some(&app.register), Some("ghost"), true).await,
        Err(InitRegisterError::UnknownAccount)
    ));
    let register_id = app.initialize_register("operator").await;
    app.check().await.unwrap();
    let action: String =
        sqlx::query_scalar("SELECT action FROM audit_log_entries WHERE target_id = $1")
            .bind(register_id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(action, "redaction_register.initialized");
    assert!(matches!(
        init_redaction_register(&app.pool, Some(&app.register), Some("operator"), true).await,
        Err(InitRegisterError::DatabaseNotEmpty)
    ));

    let other_directory = tempfile::tempdir().unwrap();
    let other = RedactionRegister::local(other_directory.path(), VALIDITY).unwrap();
    assert!(matches!(
        init_redaction_register(&app.pool, Some(&other), Some("operator"), true).await,
        Err(InitRegisterError::DatabaseNotEmpty)
    ));
    assert!(matches!(
        check_redaction_register(&app.pool, Some(&other)).await,
        Err(RegisterCheckError::IdentityMissing)
    ));
    other.put_identity(Uuid::now_v7()).await.unwrap();
    assert!(matches!(
        check_redaction_register(&app.pool, Some(&other)).await,
        Err(RegisterCheckError::IdentityMismatch)
    ));
    drop(admin);
}

#[sqlx::test(migrations = "../migrations")]
async fn refuses_init_with_existing_redactions(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("rows").await;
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

    assert!(matches!(
        init_redaction_register(&app.pool, Some(&app.register), Some("admin_rows"), true).await,
        Err(InitRegisterError::LocationNotEmpty)
    ));
    let empty = tempfile::tempdir().unwrap();
    let register = RedactionRegister::local(empty.path(), VALIDITY).unwrap();
    assert!(matches!(
        init_redaction_register(&app.pool, Some(&register), Some("admin_rows"), true).await,
        Err(InitRegisterError::DatabaseNotEmpty)
    ));
}

#[sqlx::test(migrations = "../migrations")]
async fn blocks_a_start_without_a_register_when_rows_exist(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("norow").await;
    check_redaction_register(&app.pool, None).await.unwrap();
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

    assert!(matches!(
        check_redaction_register(&app.pool, None).await,
        Err(RegisterCheckError::NotConfigured)
    ));
}

#[sqlx::test(migrations = "../migrations")]
async fn blocks_a_start_on_a_missing_object_only_within_the_retention(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("missing").await;
    app.initialize_register("admin_missing").await;
    let id = Uuid::now_v7();
    app.execute(
        &fixture.admin,
        &request(id, &fixture.article, &paragraph_targets(&fixture)),
    )
    .await;
    app.check().await.unwrap();

    std::fs::remove_file(app.register_file(&format!("{id}.json"))).unwrap();
    assert!(matches!(
        app.check().await,
        Err(RegisterCheckError::Incomplete { count: 1, .. })
    ));
    sqlx::query("UPDATE redaction_register_outbox SET written_at = now() - interval '2 hours'")
        .execute(&app.pool)
        .await
        .unwrap();
    app.check().await.unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn replays_after_a_restore_and_adopts_the_identity(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("replay").await;
    app.initialize_register("admin_replay").await;
    app.snapshot().await;
    let id = Uuid::now_v7();
    app.execute(
        &fixture.admin,
        &request(id, &fixture.article, &paragraph_targets(&fixture)),
    )
    .await;
    app.restore(false).await;
    assert!(
        app.stored_document(&fixture.first)
            .await
            .to_string()
            .contains("Secret")
    );

    assert!(matches!(
        app.check().await,
        Err(RegisterCheckError::NotAdopted)
    ));
    let report = app.replay("admin_replay").await;

    assert!(report.identity_adopted);
    assert_eq!(report.entries.len(), 1);
    assert_eq!(report.entries[0].redacted, 2);
    assert_eq!(report.entries[0].remapped, 1);
    for revision in [&fixture.first, &fixture.second] {
        let text = app.stored_document(revision).await.to_string();
        assert!(!text.contains("Secret"), "{text}");
        assert!(text.contains("\"redaction\""));
    }
    assert_ne!(
        paragraph_id(&app.stored_document(&fixture.head).await),
        PARAGRAPH
    );
    let replay_row: (Uuid, Option<Uuid>) =
        sqlx::query_as("SELECT actor_id, replay_of FROM redactions")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(replay_row.1, Some(id));
    let admin_id =
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM identities WHERE username = 'admin_replay'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(replay_row.0, admin_id);
    let details: serde_json::Value = sqlx::query_scalar(
        "SELECT details FROM audit_log_entries WHERE action = 'content.redaction_replayed'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(details["identity_adopted"], true);
    assert_eq!(details["source"], "command_line");
    assert_eq!(details["replay_of"], id.to_string());
    app.check().await.unwrap();

    let again = app.replay("admin_replay").await;
    assert!(again.entries.is_empty());
    assert_eq!(app.count("redactions").await, 1);

    let mut retry = request(id, &fixture.article, &paragraph_targets(&fixture));
    retry["dry_run"] = json!(false);
    retry["confirm_irreversible"] = json!(true);
    retry["dry_run_digest"] = json!("0".repeat(64));
    let retried = app.redact(&fixture.admin, &retry).await;
    assert_eq!(retried.status, StatusCode::OK, "{}", retried.body);
    assert_eq!(retried.body["register"], "written");
}

#[sqlx::test(migrations = "../migrations")]
async fn blocks_the_start_on_an_unknown_entry_until_the_replay_ran(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("unknown").await;
    app.initialize_register("admin_unknown").await;
    app.snapshot().await;
    let id = Uuid::now_v7();
    app.execute(
        &fixture.admin,
        &request(id, &fixture.article, &paragraph_targets(&fixture)),
    )
    .await;
    app.restore(true).await;

    let Err(RegisterCheckError::UnknownEntries { count, ids }) = app.check().await else {
        panic!("the check passed");
    };
    assert_eq!(count, 1);
    assert!(ids.contains(&id.to_string()));
    let report = app.replay("admin_unknown").await;
    assert!(!report.identity_adopted);
    app.check().await.unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn redacts_unlisted_revisions_that_hold_a_retired_id(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("resolve").await;
    app.initialize_register("admin_resolve").await;
    app.snapshot().await;
    app.execute(
        &fixture.admin,
        &request(
            Uuid::now_v7(),
            &fixture.article,
            &paragraph_targets(&fixture),
        ),
    )
    .await;
    app.restore(true).await;
    let extra = app
        .publish_text(
            &fixture.admin,
            &fixture.article,
            &fixture.head,
            "Unlisted text.",
        )
        .await;
    let search_before = app.search_version(&fixture.article).await;

    let report = app.replay("admin_resolve").await;

    assert_eq!(report.entries[0].re_resolved, 1);
    let text = app.stored_document(&extra).await.to_string();
    assert!(!text.contains("Unlisted"), "{text}");
    assert!(app.search_version(&fixture.article).await > search_before);
    assert_eq!(app.head_of(&fixture.article).await, extra);
}

#[sqlx::test(migrations = "../migrations")]
async fn registers_media_removals_and_replays_them(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_media").await;
    app.initialize_register("admin_media").await;
    let ready = app.insert_media(&admin, "ready").await;
    let uploading = app.insert_media(&admin, "uploading").await;
    app.snapshot().await;

    for media in [ready, uploading] {
        let response = app.remove_media(&admin, media).await;
        assert_eq!(response.status, StatusCode::NO_CONTENT, "{}", response.body);
        assert!(app.written("media_removal", media).await);
        let bytes = app
            .register
            .read_entry(removal_of(media))
            .await
            .unwrap()
            .unwrap();
        assert!(
            String::from_utf8(bytes.to_vec())
                .unwrap()
                .contains("privacy")
        );
    }
    app.check().await.unwrap();
    app.restore(true).await;
    assert_eq!(app.media_status(uploading).await.0, "uploading");
    assert!(matches!(
        app.check().await,
        Err(RegisterCheckError::UnknownEntries { count: 2, .. })
    ));

    let report = app.replay("admin_media").await;

    assert_eq!(report.entries.len(), 2);
    assert_eq!(app.media_status(ready).await.0, "removed");
    assert_eq!(app.media_status(uploading).await, ("removed".to_owned(), 0));
    let reason: String = sqlx::query_scalar("SELECT removal_reason FROM media WHERE id = $1")
        .bind(ready)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(reason, "privacy");
    let replayed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_log_entries
         WHERE action = 'media.removed' AND details ->> 'source' = 'command_line'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(replayed, 2);
    assert_eq!(app.count("redaction_register_outbox").await, 0);
    app.check().await.unwrap();
    assert!(app.replay("admin_media").await.entries.is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_a_redaction_and_a_media_removal_with_the_same_id_apart(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("collide").await;
    let media = app.insert_media(&fixture.admin, "ready").await;
    let body = request(media, &fixture.article, &json!({ "media": [media] }));

    let response = app.execute(&fixture.admin, &body).await;

    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert!(app.written("redaction", media).await);
    assert!(app.written("media_removal", media).await);
    assert!(
        app.register
            .read_entry(entry_of(media))
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        app.register
            .read_entry(removal_of(media))
            .await
            .unwrap()
            .is_some()
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_the_case_for_the_completion_check(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("case").await;
    let media = app.insert_media(&fixture.admin, "ready").await;
    let id = Uuid::now_v7();
    let targets = json!({
        "revisions": [fixture.first],
        "elements": [PARAGRAPH],
        "media": [media]
    });
    let response = app
        .execute(&fixture.admin, &request(id, &fixture.article, &targets))
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);

    let report = check_redaction_case(&app.pool, &DocumentReads::default(), CASE)
        .await
        .unwrap()
        .to_string();

    assert!(
        report.contains(&format!(
            "hit article {} revision {} element {PARAGRAPH}",
            fixture.article, fixture.second
        )),
        "{report}"
    );
    assert!(report.contains(&format!("unchanged revision {}", fixture.second)));
    assert!(report.contains(&format!("remapped revision {}", fixture.head)));
    assert!(report.contains(&format!("register redaction {id} written")));
    assert!(report.contains(&format!("register media_removal {media} written")));
    assert!(!report.contains("Secret"));

    sqlx::query("UPDATE redaction_register_outbox SET written_at = NULL")
        .execute(&app.pool)
        .await
        .unwrap();
    let pending = check_redaction_case(&app.pool, &DocumentReads::default(), CASE)
        .await
        .unwrap()
        .to_string();
    assert!(pending.contains(&format!("register redaction {id} pending")));
    assert!(
        check_redaction_case(&app.pool, &DocumentReads::default(), "bad reference")
            .await
            .is_err()
    );
}

async fn profile_fixture(app: &TestApp) -> (Session, Session) {
    let admin = app.sign_in_administrator("admin_profile").await;
    let owner = app.sign_in("jane").await;
    app.publish_profile(&owner, &profile_document("Jane", SECRET))
        .await;
    sqlx::query(
        "UPDATE profiles SET biography = $2, display_name = 'Jane Secret'
         WHERE identity_id = $1",
    )
    .bind(owner.user_id)
    .bind(SECRET)
    .execute(&app.pool)
    .await
    .unwrap();
    app.initialize_register("admin_profile").await;
    app.snapshot().await;
    (admin, owner)
}

fn profile_request(id: Uuid) -> Value {
    json!({
        "id": id,
        "category": "privacy",
        "case_reference": CASE,
        "dry_run": true,
        "subject": { "type": "profile", "username": "jane" },
        "targets": {
            "elements": [PARAGRAPH],
            "biography": true,
            "display_name": true,
            "withdraw_document": true
        }
    })
}

#[sqlx::test(migrations = "../migrations")]
async fn replays_a_profile_redaction_after_a_restore(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner) = profile_fixture(&app).await;
    let id = Uuid::now_v7();
    let executed = app.execute(&admin, &profile_request(id)).await;
    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    assert_eq!(executed.body["register"], "written");
    assert!(app.register_file(&format!("{id}.json")).exists());
    app.restore(false).await;
    let restored = app.profile_state(&owner).await;
    assert!(restored.0.contains("Secret"));
    assert_eq!(restored.2, "public");

    let report = app.replay("admin_profile").await;

    assert_eq!(report.entries.len(), 1);
    assert_eq!(report.entries[0].redacted, 1);
    assert_eq!(report.entries[0].fallbacks, 0);
    let (biography, display_name, visibility, document) = app.profile_state(&owner).await;
    assert_eq!(biography, "");
    assert_eq!(display_name, "jane");
    assert_eq!(visibility, "private");
    let text = document.to_string();
    assert!(!text.contains("Secret"), "{text}");
    assert_ne!(paragraph_id(&document), PARAGRAPH);
    let replay_row: (Option<Uuid>, Option<Uuid>, String) =
        sqlx::query_as("SELECT actor_id, replay_of, subject_type FROM redactions")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(replay_row.1, Some(id));
    assert_eq!(replay_row.2, "profile");
    assert!(replay_row.0.is_some());
    let details: Value = sqlx::query_scalar(
        "SELECT details FROM audit_log_entries WHERE action = 'content.redaction_replayed'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(details["replay_of"], id.to_string());
    assert_eq!(details["subject"]["type"], "profile");
    assert!(!details.to_string().contains("Secret"));
    app.check().await.unwrap();

    let before = app.profile_state(&owner).await;
    let again = app.replay("admin_profile").await;
    assert!(again.entries.is_empty());
    assert_eq!(app.count("redactions").await, 1);
    assert_eq!(app.profile_state(&owner).await, before);
}

#[sqlx::test(migrations = "../migrations")]
async fn replays_a_profile_redaction_with_the_marker_document_when_unreadable(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner) = profile_fixture(&app).await;
    let executed = app.execute(&admin, &profile_request(Uuid::now_v7())).await;
    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    app.restore(false).await;
    sqlx::query(
        "UPDATE profile_documents SET document = jsonb_set(document, '{schema}', '999')
         WHERE identity_id = $1",
    )
    .bind(owner.user_id)
    .execute(&app.pool)
    .await
    .unwrap();

    let report = app.replay("admin_profile").await;

    assert_eq!(report.entries[0].fallbacks, 1);
    let (_, _, visibility, document) = app.profile_state(&owner).await;
    assert_eq!(visibility, "private");
    let text = document.to_string();
    assert!(!text.contains("Secret"), "{text}");
    assert!(text.contains("\"redaction\""));
    assert_eq!(
        document["nodes"][document["root"].as_str().unwrap()]["type"],
        "profile"
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn writes_only_the_replay_row_when_the_identity_is_missing(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner) = profile_fixture(&app).await;
    let id = Uuid::now_v7();
    app.execute(&admin, &profile_request(id)).await;
    app.restore(false).await;
    sqlx::query("DELETE FROM profile_documents WHERE identity_id = $1")
        .bind(owner.user_id)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM profiles WHERE identity_id = $1")
        .bind(owner.user_id)
        .execute(&app.pool)
        .await
        .unwrap();

    let report = app.replay("admin_profile").await;

    assert_eq!(report.entries.len(), 1);
    assert_eq!(report.entries[0].skipped, 1);
    assert_eq!(app.count("redactions").await, 1);
    app.check().await.unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn replays_without_an_actor_only_while_no_account_is_verified(pool: PgPool) {
    let app = TestApp::new(pool);
    let register_id = init_redaction_register(&app.pool, Some(&app.register), None, true)
        .await
        .unwrap()
        .register_id;
    let initialized: (Option<Uuid>, Value) = sqlx::query_as(
        "SELECT actor_id, details FROM audit_log_entries
         WHERE action = 'redaction_register.initialized' AND target_id = $1",
    )
    .bind(register_id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(initialized.0, None);
    assert_eq!(initialized.1["source"], "command_line");

    let fixture = app.fixture("anonymous").await;
    app.snapshot().await;
    let id = Uuid::now_v7();
    app.execute(
        &fixture.admin,
        &request(id, &fixture.article, &paragraph_targets(&fixture)),
    )
    .await;
    app.restore(true).await;

    let refused = app.try_replay(None).await.err().unwrap();
    assert!(matches!(refused, ReplayError::ActorRequired), "{refused}");
    assert!(
        refused
            .to_string()
            .contains("--actor <username> is required")
    );
    assert_eq!(app.count("redactions").await, 0);
    assert!(app.check().await.is_err());
    sqlx::query("UPDATE users SET verification_deadline = now() + interval '1 day'")
        .execute(&app.pool)
        .await
        .unwrap();

    let report = app.try_replay(None).await.unwrap();

    assert_eq!(report.entries.len(), 1);
    let replay_row: (Option<Uuid>, Option<Uuid>) =
        sqlx::query_as("SELECT actor_id, replay_of FROM redactions")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(replay_row, (None, Some(id)));
    let details: (Option<Uuid>, Value) = sqlx::query_as(
        "SELECT actor_id, details FROM audit_log_entries
         WHERE action = 'content.redaction_replayed'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(details.0, None);
    assert_eq!(details.1["source"], "command_line");
    app.check().await.unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_a_redaction_row_without_an_actor_unless_it_is_a_replay(pool: PgPool) {
    let insert = |replay_of: Option<Uuid>| {
        sqlx::query(
            "INSERT INTO redactions
                 (id, actor_id, category, case_reference, subject_type, subject_id, targets,
                  affected, replay_of)
             VALUES ($1, NULL, 'privacy', 'T-1', 'article', $2, '{}'::jsonb, '{}'::jsonb, $3)",
        )
        .bind(Uuid::now_v7())
        .bind(Uuid::now_v7())
        .bind(replay_of)
    };

    let rejected = insert(None).execute(&pool).await.unwrap_err();
    let code = rejected
        .as_database_error()
        .and_then(|error| error.code())
        .map(|code| code.into_owned());
    assert_eq!(code.as_deref(), Some("23514"));
    insert(Some(Uuid::now_v7())).execute(&pool).await.unwrap();
}

impl TestApp {
    async fn create_draft(&self, session: &Session, body: &Value) -> String {
        let created = self
            .send(Method::POST, "/api/v1/drafts", Some(session), Some(body))
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
        created.body["draft"]["id"].as_str().unwrap().to_owned()
    }

    async fn read_draft(&self, session: &Session, draft: &str) -> Value {
        let response = self
            .send(
                Method::GET,
                &format!("/api/v1/drafts/{draft}"),
                Some(session),
                None,
            )
            .await;
        assert_eq!(response.status, StatusCode::OK, "{}", response.body);
        response.body
    }

    async fn replay_audit_details(&self) -> Vec<Value> {
        sqlx::query_scalar(
            "SELECT details FROM audit_log_entries
             WHERE action = 'content.redaction_replayed' ORDER BY id",
        )
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn rewrites_an_article_draft_during_the_replay(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("replaydraft").await;
    app.initialize_register("admin_replaydraft").await;
    app.snapshot().await;
    let id = Uuid::now_v7();
    let executed = app
        .execute(
            &fixture.admin,
            &request(id, &fixture.article, &paragraph_targets(&fixture)),
        )
        .await;
    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    app.restore(false).await;
    let draft = app
        .create_draft(
            &fixture.admin,
            &json!({
                "kind": "article",
                "article_id": fixture.article,
                "base_revision_id": fixture.head,
                "document": document("Rhemon", SECRET)
            }),
        )
        .await;
    assert!(
        app.read_draft(&fixture.admin, &draft)
            .await
            .to_string()
            .contains("Secret")
    );

    let report = app.replay("admin_replaydraft").await;

    assert_eq!(report.entries.len(), 1);
    let stored = app.read_draft(&fixture.admin, &draft).await;
    assert!(!stored.to_string().contains("Secret"), "{stored}");
    assert_eq!(stored["draft"]["version"], 2);
    assert!(stored["draft"]["redacted_at"].is_string());
    assert_ne!(paragraph_id(&stored["document"]), PARAGRAPH);
    let details = app.replay_audit_details().await;
    assert_eq!(details[0]["drafts"], 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn rewrites_a_profile_draft_during_the_replay(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner) = profile_fixture(&app).await;
    let executed = app.execute(&admin, &profile_request(Uuid::now_v7())).await;
    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    app.restore(false).await;
    let head: Uuid =
        sqlx::query_scalar("SELECT revision_id FROM profile_documents WHERE identity_id = $1")
            .bind(owner.user_id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    let draft = app
        .create_draft(
            &owner,
            &json!({
                "kind": "profile",
                "base_revision_id": head,
                "document": profile_document("Jane", SECRET)
            }),
        )
        .await;

    let report = app.replay("admin_profile").await;

    assert_eq!(report.entries.len(), 1);
    let stored = app.read_draft(&owner, &draft).await;
    assert!(!stored.to_string().contains("Secret"), "{stored}");
    assert_eq!(stored["draft"]["version"], 2);
    assert!(stored["draft"]["redacted_at"].is_string());
    assert_ne!(paragraph_id(&stored["document"]), PARAGRAPH);
}

#[sqlx::test(migrations = "../migrations")]
async fn applies_the_remaining_entries_when_a_replay_was_interrupted(pool: PgPool) {
    let app = TestApp::new(pool);
    let first = app.fixture("interruptone").await;
    let second = app.fixture("interrupttwo").await;
    app.initialize_register("admin_interruptone").await;
    app.snapshot().await;
    let first_id = Uuid::now_v7();
    let second_id = Uuid::now_v7();
    for (id, fixture) in [(first_id, &first), (second_id, &second)] {
        let executed = app
            .execute(
                &fixture.admin,
                &request(id, &fixture.article, &paragraph_targets(fixture)),
            )
            .await;
        assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    }
    app.restore(false).await;
    for statement in [
        "CREATE FUNCTION interrupt_replay() RETURNS trigger LANGUAGE plpgsql AS
         $$ BEGIN RAISE EXCEPTION 'interrupted'; END $$"
            .to_owned(),
        format!(
            "CREATE TRIGGER interrupt_replay BEFORE INSERT ON redactions
             FOR EACH ROW WHEN (NEW.replay_of = '{second_id}')
             EXECUTE FUNCTION interrupt_replay()"
        ),
    ] {
        sqlx::query(sqlx::AssertSqlSafe(statement))
            .execute(&app.pool)
            .await
            .unwrap();
    }

    let interrupted = reapply_redactions(
        &app.pool,
        &app.register,
        &DocumentReads::default(),
        Some("admin_interruptone"),
    )
    .await;

    assert!(interrupted.is_err());
    assert_eq!(app.count("redactions").await, 1);
    let first_documents = [
        app.stored_document(&first.first).await,
        app.stored_document(&first.head).await,
    ];
    assert!(!first_documents[0].to_string().contains("Secret"));
    assert!(
        app.stored_document(&second.first)
            .await
            .to_string()
            .contains("Secret")
    );
    sqlx::query("DROP TRIGGER interrupt_replay ON redactions")
        .execute(&app.pool)
        .await
        .unwrap();

    let resumed = app.replay("admin_interruptone").await;

    assert_eq!(resumed.entries.len(), 1);
    assert_eq!(resumed.entries[0].entry, entry_of(second_id));
    assert_eq!(app.count("redactions").await, 2);
    assert_eq!(
        [
            app.stored_document(&first.first).await,
            app.stored_document(&first.head).await,
        ],
        first_documents
    );
    assert!(
        !app.stored_document(&second.first)
            .await
            .to_string()
            .contains("Secret")
    );
    let details = app.replay_audit_details().await;
    assert_eq!(details.len(), 2);
    assert_eq!(details[0]["replay_of"], first_id.to_string());
    assert_eq!(details[1]["replay_of"], second_id.to_string());
    assert!(app.replay("admin_interruptone").await.entries.is_empty());
    assert_eq!(app.count("redactions").await, 2);
    app.check().await.unwrap();
}
