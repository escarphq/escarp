// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{
    net::SocketAddr,
    num::{NonZeroU64, NonZeroUsize},
    sync::{Arc, LazyLock},
    time::Duration,
};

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
    document_reads::DocumentReads,
    drafts::clean_up_publication_receipts,
    state::AppState,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

static PASSWORD: LazyLock<String> = LazyLock::new(|| Uuid::now_v7().to_string());

const CLIENT: &str = "198.51.100.7";
const CSRF_HEADER: &str = "x-csrf-token";
const VALIDITY: Duration = Duration::from_secs(3600);
const UNLIMITED_REQUESTS: u32 = 1_000;
const WAIT_ATTEMPTS: u32 = 400;
const WAIT_STEP: Duration = Duration::from_millis(25);
const SINGLE_READ_MEMORY_BYTES: u64 = 128 * 1024;

const OWN_DOCUMENT: &str = "/api/v1/account/profile/document";
const VISIBILITY: &str = "/api/v1/account/profile/document/visibility";
const JANE_DOCUMENT: &str = "/api/v1/users/jane/document";

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";
const WIDGET: &str = "00000000-0000-7000-8000-000000000003";
const SHAPE: &str = "00000000-0000-7000-8000-000000000004";
const MAX_CANVAS_HEIGHT: u32 = 20_000;

fn profile(title: &str, media: &[Uuid]) -> Value {
    document("profile", title, media)
}

fn document(root: &str, title: &str, media: &[Uuid]) -> Value {
    let mut children = vec![json!(HEADING)];
    let mut nodes = json!({
        HEADING: { "type": "heading", "content": [{ "type": "text", "text": title }] }
    });
    for (index, media) in media.iter().enumerate() {
        let node = format!("00000000-0000-7000-8000-0000000001{index:02}");
        nodes[&node] = json!({ "type": "figure", "media": media, "alt": "An image" });
        children.push(json!(node));
    }
    nodes[ROOT] = json!({ "type": root, "children": children });
    json!({ "schema": 1, "root": ROOT, "nodes": nodes })
}

fn free_profile(compact_height: u32, wide_height: u32) -> Value {
    let mut document = profile("Jane", &[]);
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
        for (node, y, node_height) in [(HEADING, 0, 40), (SHAPE, 100, height - 100)] {
            document["nodes"][node]["frames"][breakpoint] =
                json!({ "x": 0, "y": y, "width": 300, "height": node_height, "z": 0 });
        }
    }
    document
}

fn with_widget(mut document: Value, question: &str) -> Value {
    document["nodes"][WIDGET] = json!({ "type": "poll", "question": question });
    document["nodes"][ROOT]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(WIDGET));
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
    fn expect(self, status: StatusCode) -> Self {
        assert_eq!(self.status, status, "{}", self.body);
        self
    }

    fn expect_error(self, status: StatusCode, code: &str) -> Self {
        let response = self.expect(status);
        assert_eq!(response.body["error"]["code"], code, "{}", response.body);
        response
    }

    fn expect_media_error(self, status: StatusCode, code: &str, media: Uuid) {
        let response = self.expect_error(status, code);
        assert_eq!(
            response.body["error"]["details"]["media_id"],
            json!(media.to_string())
        );
    }

    fn revision(&self) -> String {
        self.body["profile_document"]["revision_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn title(&self) -> &str {
        self.body["profile_document"]["document"]["nodes"][HEADING]["content"][0]["text"]
            .as_str()
            .unwrap()
    }

    fn visibility(&self) -> &str {
        self.body["profile_document"]["visibility"]
            .as_str()
            .unwrap()
    }

    fn is_not_stored(&self) -> bool {
        self.headers[CACHE_CONTROL] == "no-store"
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
        Self::with_drafts(pool, &DraftConfig::default())
    }

    fn with_drafts(pool: PgPool, drafts: &DraftConfig) -> Self {
        Self::with_document_reads(pool, drafts, Arc::default())
    }

    fn with_document_reads(
        pool: PgPool,
        drafts: &DraftConfig,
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
            &ArticleConfig::default(),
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

    async fn send(&self, request: Request<Body>) -> ApiResponse {
        let mut request = request;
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

    async fn read(&self, path: &str, session: Option<&Session>) -> ApiResponse {
        let mut builder = Request::get(path);
        if let Some(session) = session {
            builder = builder.header(COOKIE, &session.cookie);
        }
        self.send(builder.body(Body::empty()).unwrap()).await
    }

    async fn write(
        &self,
        method: Method,
        path: &str,
        session: &Session,
        body: &Value,
    ) -> ApiResponse {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header(COOKIE, &session.cookie)
            .header(CSRF_HEADER, &session.csrf_token)
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(confirm_licence(path, body).to_string()))
            .unwrap();
        self.send(request).await
    }

    async fn sign_in(&self, username: &str) -> Session {
        let user_id = self.register(username).await;
        let limits = EmailVerificationLimits {
            per_recipient: UNLIMITED_REQUESTS,
            per_account: UNLIMITED_REQUESTS,
            window: VALIDITY,
        };
        let key = RecipientHashKey::from_hex(&Uuid::now_v7().simple().to_string().repeat(2));
        let issued =
            issue_email_verification(&self.pool, user_id, &limits, &key.unwrap(), VALIDITY)
                .await
                .unwrap();
        confirm_email_verification(&self.pool, issued.token.as_str())
            .await
            .unwrap();

        let body = json!({ "identifier": username, "password": PASSWORD.as_str() });
        let request = Request::post("/api/v1/auth/login")
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = self.send(request).await.expect(StatusCode::OK);
        let cookie = response.headers[SET_COOKIE].to_str().unwrap();
        Session {
            user_id,
            cookie: cookie.split(';').next().unwrap().to_owned(),
            csrf_token: response.body["csrf_token"].as_str().unwrap().to_owned(),
        }
    }

    async fn register(&self, username: &str) -> IdentityId {
        let hasher = PasswordHasher::new(NonZeroUsize::new(4).unwrap(), 16, VALIDITY);
        let registration = Registration::parse(
            username,
            None,
            &format!("{username}@example.com"),
            PASSWORD.clone(),
        )
        .unwrap();
        register_user(&self.pool, &hasher, registration, VALIDITY)
            .await
            .unwrap()
    }

    async fn create_draft(
        &self,
        session: &Session,
        base: Option<&str>,
        document: &Value,
    ) -> ApiResponse {
        let mut body = json!({ "kind": "profile", "document": document });
        if let Some(base) = base {
            body["base_revision_id"] = json!(base);
        }
        self.write(Method::POST, "/api/v1/drafts", session, &body)
            .await
    }

    async fn publish_draft(&self, session: &Session, draft: &str, version: i64) -> ApiResponse {
        self.write(
            Method::POST,
            &format!("/api/v1/drafts/{draft}/publish"),
            session,
            &json!({ "version": version }),
        )
        .await
    }

    async fn publish(
        &self,
        session: &Session,
        base: Option<&str>,
        document: &Value,
    ) -> ApiResponse {
        let created = self
            .create_draft(session, base, document)
            .await
            .expect(StatusCode::CREATED);
        let draft = draft_id(&created);
        self.publish_draft(session, &draft, 1).await
    }

    async fn reject_publication(
        &self,
        session: &Session,
        base: Option<&str>,
        document: &Value,
        code: &str,
    ) -> ApiResponse {
        let created = self
            .create_draft(session, base, document)
            .await
            .expect(StatusCode::CREATED);
        let draft = draft_id(&created);
        let rejected = self
            .publish_draft(session, &draft, 1)
            .await
            .expect_error(StatusCode::BAD_REQUEST, code);
        self.write(
            Method::DELETE,
            &format!("/api/v1/drafts/{draft}?version=1"),
            session,
            &Value::Null,
        )
        .await
        .expect(StatusCode::NO_CONTENT);
        rejected
    }

    async fn set_visibility(&self, session: &Session, visibility: &str) -> ApiResponse {
        self.write(
            Method::PUT,
            VISIBILITY,
            session,
            &json!({ "visibility": visibility }),
        )
        .await
    }

    async fn delete_document(&self, session: &Session, revision: &str) -> ApiResponse {
        self.write(
            Method::DELETE,
            &format!("{OWN_DOCUMENT}?revision_id={revision}"),
            session,
            &Value::Null,
        )
        .await
    }

    async fn publish_article(&self, session: &Session, slug: &str, media: &[Uuid]) {
        let body = json!({ "slug": slug, "language": "en", "document": document("article", "Article", media) });
        self.write(Method::POST, "/api/v1/articles", session, &body)
            .await
            .expect(StatusCode::CREATED);
    }

    async fn set_avatar(&self, session: &Session, version: i64, media: Option<Uuid>) {
        self.write(
            Method::PATCH,
            "/api/v1/account/profile",
            session,
            &json!({ "version": version, "avatar_media_id": media }),
        )
        .await
        .expect(StatusCode::OK);
    }

    async fn insert_media(&self, owner: &Session, status: &str, released: bool) -> Uuid {
        let id = Uuid::now_v7();
        let sha256 = [id.into_bytes(), id.into_bytes()].concat();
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
             VALUES ($1, $2, $3, 'image/png', 100, $4, 10, 10, 'CC0-1.0',
                     CASE WHEN $5 THEN now() END)",
        )
        .bind(id)
        .bind(owner.user_id)
        .bind(status)
        .bind(&sha256)
        .bind(released)
        .execute(&self.pool)
        .await
        .unwrap();
        id
    }

    async fn insert_image(&self, owner: &Session) -> Uuid {
        self.insert_media(owner, "ready", true).await
    }

    async fn is_public(&self, media: Uuid) -> bool {
        let (visibility, published, released): (String, bool, bool) = sqlx::query_as(
            "SELECT visibility, published_at IS NOT NULL, released_at IS NOT NULL
             FROM media WHERE id = $1",
        )
        .bind(media)
        .fetch_one(&self.pool)
        .await
        .unwrap();
        assert_eq!(visibility == "public", published);
        assert!(released);
        visibility == "public"
    }

    async fn remove_media(&self, media: Uuid) {
        sqlx::query(
            "UPDATE media
             SET status = 'removed', removal_reason = 'other', removed_at = now()
             WHERE id = $1",
        )
        .bind(media)
        .execute(&self.pool)
        .await
        .unwrap();
    }

    async fn count(&self, table: &'static str) -> i64 {
        let query = match table {
            "document_drafts" => "SELECT count(*) FROM document_drafts",
            "document_draft_media" => "SELECT count(*) FROM document_draft_media",
            "article_revisions" => "SELECT count(*) FROM article_revisions",
            "profile_documents" => "SELECT count(*) FROM profile_documents",
            "profile_document_media" => "SELECT count(*) FROM profile_document_media",
            "profile_draft_publications" => "SELECT count(*) FROM profile_draft_publications",
            _ => unreachable!(),
        };
        sqlx::query_scalar(query)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn wait_for_lock_waiters(&self, expected: i64) {
        for _ in 0..WAIT_ATTEMPTS {
            let waiting: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_stat_activity
                 WHERE datname = current_database() AND wait_event_type = 'Lock'",
            )
            .fetch_one(&self.pool)
            .await
            .unwrap();
            if waiting >= expected {
                return;
            }
            tokio::time::sleep(WAIT_STEP).await;
        }
        panic!("no request waited for the lock");
    }
}

fn draft_id(response: &ApiResponse) -> String {
    response.body["draft"]["id"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrations = "../migrations")]
async fn answers_busy_while_document_reads_are_exhausted(pool: PgPool) {
    let reads = Arc::new(DocumentReads::new(
        NonZeroU64::new(SINGLE_READ_MEMORY_BYTES).unwrap(),
    ));
    let app = TestApp::with_document_reads(pool, &DraftConfig::default(), Arc::clone(&reads));
    let jane = app.sign_in("jane").await;
    let created = app
        .create_draft(&jane, None, &profile("Jane", &[]))
        .await
        .expect(StatusCode::CREATED);
    let draft = draft_id(&created);
    let published = app
        .publish_draft(&jane, &draft, 1)
        .await
        .expect(StatusCode::OK);

    let held = reads.reserve(u64::MAX).await.unwrap();
    for busy in [
        app.read(OWN_DOCUMENT, Some(&jane)).await,
        app.read(JANE_DOCUMENT, None).await,
        app.publish_draft(&jane, &draft, 1).await,
    ] {
        let busy = busy.expect_error(StatusCode::SERVICE_UNAVAILABLE, "service_busy");
        assert_eq!(busy.headers[RETRY_AFTER], "5");
    }
    drop(held);

    app.read(JANE_DOCUMENT, None).await.expect(StatusCode::OK);
    let replayed = app
        .publish_draft(&jane, &draft, 1)
        .await
        .expect(StatusCode::OK);
    assert_eq!(replayed.body, published.body);
    app.publish_draft(&jane, &draft, 2)
        .await
        .expect_error(StatusCode::CONFLICT, "draft_published");
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_a_private_draft_as_the_public_profile_document(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;

    let none = app
        .read(OWN_DOCUMENT, Some(&jane))
        .await
        .expect(StatusCode::OK);
    assert_eq!(
        none.body,
        json!({
            "profile_document": null,
            "licence_consent": {
                "required": true,
                "licence": { "key": "CC-BY-SA-4.0", "terms_version": "1" },
                "reason": "missing"
            }
        })
    );
    assert!(none.is_not_stored());

    let created = app
        .create_draft(&jane, None, &profile("Jane", &[]))
        .await
        .expect(StatusCode::CREATED);
    let metadata = &created.body["draft"];
    assert_eq!(metadata["kind"], "profile");
    assert_eq!(metadata["title"], "Jane");
    assert_eq!(metadata["language"], "und");
    for field in ["article_id", "base_revision_id", "slug"] {
        assert_eq!(metadata[field], Value::Null, "{field}");
    }
    app.read(JANE_DOCUMENT, Some(&jane))
        .await
        .expect_error(StatusCode::NOT_FOUND, "not_found");

    let published = app
        .publish_draft(&jane, &draft_id(&created), 1)
        .await
        .expect(StatusCode::OK);
    assert!(published.is_not_stored());
    assert_eq!(published.visibility(), "public");
    assert_eq!(published.title(), "Jane");
    assert_eq!(app.count("document_drafts").await, 0);

    let own = app
        .read(OWN_DOCUMENT, Some(&jane))
        .await
        .expect(StatusCode::OK);
    assert_eq!(own.body, published.body);

    assert_eq!(
        published.body["profile_document"]["redaction_generation"],
        0
    );

    let public = app.read(JANE_DOCUMENT, None).await.expect(StatusCode::OK);
    let mut expected = published.body.clone();
    let expected_document = expected["profile_document"].as_object_mut().unwrap();
    expected_document.remove("visibility");
    expected_document.remove("redaction_generation");
    expected.as_object_mut().unwrap().remove("licence_consent");
    assert_eq!(public.body, expected);
    assert_eq!(public.headers[CACHE_CONTROL], "public, max-age=60");
    assert!(
        !public
            .body
            .to_string()
            .contains(&jane.user_id.as_uuid().to_string())
    );
    let unchanged = Request::get(JANE_DOCUMENT)
        .header(IF_NONE_MATCH, &public.headers[ETAG])
        .body(Body::empty())
        .unwrap();
    app.send(unchanged).await.expect(StatusCode::NOT_MODIFIED);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_the_profile_header_independent_of_the_document(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let before = app.read("/api/v1/users/jane", None).await;

    let first = app
        .publish(&jane, None, &profile("First", &[]))
        .await
        .expect(StatusCode::OK);
    assert_eq!(app.read("/api/v1/users/jane", None).await.body, before.body);

    app.write(
        Method::PATCH,
        "/api/v1/account/profile",
        &jane,
        &json!({ "version": 1, "display_name": "Jane Doe", "biography": "Hello" }),
    )
    .await
    .expect(StatusCode::OK);
    let own = app.read(OWN_DOCUMENT, Some(&jane)).await;
    assert_eq!(own.body, first.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_a_session_and_csrf_token(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut jane = app.sign_in("jane").await;
    let revision = app
        .publish(&jane, None, &profile("Jane", &[]))
        .await
        .expect(StatusCode::OK)
        .revision();

    let anonymous = app.read(OWN_DOCUMENT, None).await;
    anonymous.expect_error(StatusCode::UNAUTHORIZED, "unauthenticated");

    jane.csrf_token = "0".repeat(64);
    app.set_visibility(&jane, "private")
        .await
        .expect_error(StatusCode::FORBIDDEN, "csrf_token_invalid");
    app.delete_document(&jane, &revision)
        .await
        .expect_error(StatusCode::FORBIDDEN, "csrf_token_invalid");
    app.read(JANE_DOCUMENT, None).await.expect(StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_drafts_and_withdrawn_documents_private_to_their_owner(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let revision = app
        .publish(&jane, None, &profile("Jane", &[]))
        .await
        .expect(StatusCode::OK)
        .revision();
    let created = app
        .create_draft(&jane, Some(&revision), &profile("Unfinished", &[]))
        .await
        .expect(StatusCode::CREATED);
    let draft = draft_id(&created);
    app.set_visibility(&jane, "private")
        .await
        .expect(StatusCode::NO_CONTENT);

    let path = format!("/api/v1/drafts/{draft}");
    app.read(&path, Some(&john))
        .await
        .expect_error(StatusCode::NOT_FOUND, "not_found");
    app.write(
        Method::PUT,
        &path,
        &john,
        &json!({ "version": 1, "document": profile("Stolen", &[]) }),
    )
    .await
    .expect_error(StatusCode::NOT_FOUND, "not_found");
    app.publish_draft(&john, &draft, 1)
        .await
        .expect_error(StatusCode::NOT_FOUND, "not_found");
    let drafts = app.read("/api/v1/drafts", Some(&john)).await;
    assert_eq!(drafts.body["drafts"], json!([]));

    let johns = app.read(OWN_DOCUMENT, Some(&john)).await;
    assert_eq!(johns.body["profile_document"], Value::Null);
    app.delete_document(&john, &revision)
        .await
        .expect_error(StatusCode::NOT_FOUND, "not_found");
    app.set_visibility(&john, "public")
        .await
        .expect_error(StatusCode::NOT_FOUND, "not_found");

    let missing = app.read("/api/v1/users/nobody/document", None).await;
    for viewer in [None, Some(&john), Some(&jane)] {
        let withdrawn = app.read(JANE_DOCUMENT, viewer).await;
        assert_eq!(withdrawn.status, StatusCode::NOT_FOUND);
        assert_eq!(withdrawn.body, missing.body);
    }
    let without_document = app.read("/api/v1/users/john/document", None).await;
    assert_eq!(without_document.body, missing.body);
    app.read(OWN_DOCUMENT, Some(&jane))
        .await
        .expect(StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn hides_documents_of_unverified_accounts(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    app.publish(&jane, None, &profile("Jane", &[]))
        .await
        .expect(StatusCode::OK);
    sqlx::query("UPDATE users SET verification_deadline = now() WHERE id = $1")
        .bind(jane.user_id)
        .execute(&app.pool)
        .await
        .unwrap();

    app.read(JANE_DOCUMENT, None)
        .await
        .expect_error(StatusCode::NOT_FOUND, "not_found");
}

#[sqlx::test(migrations = "../migrations")]
async fn withdraws_and_republishes_without_a_new_revision(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    app.set_visibility(&jane, "private")
        .await
        .expect_error(StatusCode::NOT_FOUND, "not_found");
    let published = app
        .publish(&jane, None, &profile("Jane", &[]))
        .await
        .expect(StatusCode::OK);
    let created = app
        .create_draft(&jane, Some(&published.revision()), &profile("Next", &[]))
        .await
        .expect(StatusCode::CREATED);

    for _ in 0..2 {
        let withdrawn = app.set_visibility(&jane, "private").await;
        assert!(withdrawn.is_not_stored());
        withdrawn.expect(StatusCode::NO_CONTENT);
    }
    let own = app.read(OWN_DOCUMENT, Some(&jane)).await;
    let mut expected = published.body.clone();
    expected["profile_document"]["visibility"] = json!("private");
    assert_eq!(own.body, expected);

    app.set_visibility(&jane, "public")
        .await
        .expect(StatusCode::NO_CONTENT);
    let own = app.read(OWN_DOCUMENT, Some(&jane)).await;
    assert_eq!(own.body, published.body);

    let next = app
        .publish_draft(&jane, &draft_id(&created), 1)
        .await
        .expect(StatusCode::OK);
    assert_eq!(next.title(), "Next");
    for body in [json!({ "visibility": "friends" }), json!({})] {
        app.write(Method::PUT, VISIBILITY, &jane, &body)
            .await
            .expect_error(StatusCode::BAD_REQUEST, "invalid_request_body");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn publishing_makes_a_withdrawn_profile_public_again(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let revision = app
        .publish(&jane, None, &profile("First", &[]))
        .await
        .revision();
    app.set_visibility(&jane, "private")
        .await
        .expect(StatusCode::NO_CONTENT);

    let second = app
        .publish(&jane, Some(&revision), &profile("Second", &[]))
        .await
        .expect(StatusCode::OK);

    assert_eq!(second.visibility(), "public");
    let public = app.read(JANE_DOCUMENT, None).await.expect(StatusCode::OK);
    assert_eq!(public.title(), "Second");
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_missing_and_stale_bases_of_public_and_withdrawn_documents(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let first = app
        .publish(&jane, None, &profile("First", &[]))
        .await
        .revision();
    let second = app
        .publish(&jane, Some(&first), &profile("Second", &[]))
        .await
        .expect(StatusCode::OK)
        .revision();

    for visibility in ["public", "private"] {
        app.set_visibility(&jane, visibility)
            .await
            .expect(StatusCode::NO_CONTENT);
        for base in [None, Some(first.as_str())] {
            let created = app
                .create_draft(&jane, base, &profile("Outdated", &[]))
                .await
                .expect(StatusCode::CREATED);
            let draft = draft_id(&created);
            let conflict = app
                .publish_draft(&jane, &draft, 1)
                .await
                .expect_error(StatusCode::CONFLICT, "revision_conflict");
            assert_eq!(
                conflict.body["error"]["details"]["head_revision_id"],
                json!(second)
            );

            let own = app.read(OWN_DOCUMENT, Some(&jane)).await;
            assert_eq!(own.title(), "Second");
            assert_eq!(own.revision(), second);
            assert_eq!(own.visibility(), visibility);
            app.write(
                Method::DELETE,
                &format!("/api/v1/drafts/{draft}?version=1"),
                &jane,
                &Value::Null,
            )
            .await
            .expect(StatusCode::NO_CONTENT);
        }
    }

    let created = app
        .create_draft(&jane, Some(&first), &profile("Third", &[]))
        .await
        .expect(StatusCode::CREATED);
    let draft = draft_id(&created);
    app.write(
        Method::PUT,
        &format!("/api/v1/drafts/{draft}"),
        &jane,
        &json!({ "version": 1, "document": profile("Third", &[]), "base_revision_id": second }),
    )
    .await
    .expect(StatusCode::OK);
    let third = app
        .publish_draft(&jane, &draft, 2)
        .await
        .expect(StatusCode::OK);
    assert_eq!(third.title(), "Third");
}

#[sqlx::test(migrations = "../migrations")]
async fn repeated_publications_change_nothing(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let image = app.insert_image(&jane).await;
    let created = app
        .create_draft(&jane, None, &profile("Jane", &[image]))
        .await
        .expect(StatusCode::CREATED);
    let draft = draft_id(&created);
    let published = app
        .publish_draft(&jane, &draft, 1)
        .await
        .expect(StatusCode::OK);

    let repeated = app
        .publish_draft(&jane, &draft, 1)
        .await
        .expect(StatusCode::OK);
    assert_eq!(repeated.body, published.body);
    app.publish_draft(&jane, &draft, 2)
        .await
        .expect_error(StatusCode::CONFLICT, "draft_published");

    app.set_visibility(&jane, "private")
        .await
        .expect(StatusCode::NO_CONTENT);
    let repeated = app
        .publish_draft(&jane, &draft, 1)
        .await
        .expect(StatusCode::OK);
    let mut expected = published.body.clone();
    expected["profile_document"]["visibility"] = json!("private");
    assert_eq!(repeated.body, expected);
    let own = app.read(OWN_DOCUMENT, Some(&jane)).await;
    assert_eq!(own.body, expected);
    app.read(JANE_DOCUMENT, None)
        .await
        .expect(StatusCode::NOT_FOUND);
    assert!(!app.is_public(image).await);

    app.publish(
        &jane,
        Some(&published.revision()),
        &profile("Replaced", &[]),
    )
    .await
    .expect(StatusCode::OK);
    let replaced = app
        .publish_draft(&jane, &draft, 1)
        .await
        .expect_error(StatusCode::CONFLICT, "draft_published");
    assert_eq!(
        replaced.body["error"]["details"],
        json!({ "revision_id": published.revision() })
    );
    let path = format!("/api/v1/drafts/{draft}");
    app.read(&path, Some(&jane))
        .await
        .expect_error(StatusCode::CONFLICT, "draft_published");
}

#[sqlx::test(migrations = "../migrations")]
async fn deletes_the_expected_document_and_keeps_the_draft(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let image = app.insert_image(&jane).await;
    let first = app
        .publish(&jane, None, &profile("First", &[image]))
        .await
        .revision();
    let second = app
        .publish(&jane, Some(&first), &profile("Second", &[image]))
        .await
        .expect(StatusCode::OK)
        .revision();
    let created = app
        .create_draft(&jane, Some(&second), &profile("Kept", &[]))
        .await
        .expect(StatusCode::CREATED);

    let stale = app
        .delete_document(&jane, &first)
        .await
        .expect_error(StatusCode::CONFLICT, "revision_conflict");
    assert_eq!(
        stale.body["error"]["details"]["head_revision_id"],
        json!(second)
    );
    app.delete_document(&jane, "first")
        .await
        .expect_error(StatusCode::BAD_REQUEST, "invalid_query");
    app.delete_document(&jane, &second)
        .await
        .expect(StatusCode::NO_CONTENT);
    app.delete_document(&jane, &second)
        .await
        .expect_error(StatusCode::NOT_FOUND, "not_found");

    assert_eq!(app.count("profile_documents").await, 0);
    assert_eq!(app.count("profile_document_media").await, 0);
    assert!(!app.is_public(image).await);
    app.read(JANE_DOCUMENT, None)
        .await
        .expect(StatusCode::NOT_FOUND);
    let republished = app
        .publish_draft(&jane, &draft_id(&created), 1)
        .await
        .expect(StatusCode::OK);
    assert_eq!(republished.title(), "Kept");
}

#[sqlx::test(migrations = "../migrations")]
async fn allows_one_profile_draft_next_to_article_drafts(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let created = app
        .create_draft(&jane, None, &profile("Jane", &[]))
        .await
        .expect(StatusCode::CREATED);
    let draft = draft_id(&created);
    let exists = app
        .create_draft(&jane, None, &profile("Again", &[]))
        .await
        .expect_error(StatusCode::CONFLICT, "draft_exists");
    assert_eq!(exists.body["error"]["details"]["draft_id"], json!(draft));
    let article = app
        .write(
            Method::POST,
            "/api/v1/drafts",
            &jane,
            &json!({ "kind": "article", "document": document("article", "Article", &[]) }),
        )
        .await
        .expect(StatusCode::CREATED);
    assert_eq!(article.body["draft"]["language"], "und");

    for (query, expected) in [("", 2), ("?kind=profile", 1), ("?kind=article", 1)] {
        let listed = app
            .read(&format!("/api/v1/drafts{query}"), Some(&jane))
            .await
            .expect(StatusCode::OK);
        assert_eq!(listed.body["drafts"].as_array().unwrap().len(), expected);
    }
    let profiles = app.read("/api/v1/drafts?kind=profile", Some(&jane)).await;
    assert_eq!(profiles.body["drafts"][0]["id"], json!(draft));
    app.read("/api/v1/drafts?kind=page", Some(&jane))
        .await
        .expect_error(StatusCode::BAD_REQUEST, "invalid_draft_kind");
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_fields_and_documents_of_the_other_kind(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = document("article", "Article", &[]);
    for body in [
        json!({ "kind": "profile", "slug": "jane", "document": profile("Jane", &[]) }),
        json!({ "kind": "profile", "article_id": Uuid::now_v7(), "document": profile("Jane", &[]) }),
        json!({
            "kind": "article",
            "article_id": Uuid::now_v7(),
            "base_revision_id": Uuid::now_v7(),
            "language": "de",
            "document": article
        }),
    ] {
        app.write(Method::POST, "/api/v1/drafts", &jane, &body)
            .await
            .expect_error(StatusCode::BAD_REQUEST, "invalid_draft_target");
    }
    app.create_draft(&jane, None, &article)
        .await
        .expect(StatusCode::BAD_REQUEST);

    let created = app
        .create_draft(&jane, None, &profile("Jane", &[]))
        .await
        .expect(StatusCode::CREATED);
    let path = format!("/api/v1/drafts/{}", draft_id(&created));
    app.write(
        Method::PUT,
        &path,
        &jane,
        &json!({ "version": 1, "document": article }),
    )
    .await
    .expect(StatusCode::BAD_REQUEST);
    app.write(
        Method::PUT,
        &path,
        &jane,
        &json!({ "version": 1, "slug": "jane", "document": profile("Jane", &[]) }),
    )
    .await
    .expect_error(StatusCode::BAD_REQUEST, "invalid_draft_target");
    app.write(
        Method::POST,
        &format!("{path}/publish"),
        &jane,
        &json!({ "version": 1, "summary": "Update" }),
    )
    .await
    .expect_error(StatusCode::BAD_REQUEST, "invalid_summary");
    app.publish_draft(&jane, &draft_id(&created), 2)
        .await
        .expect_error(StatusCode::CONFLICT, "draft_conflict");
    app.read(&path, Some(&jane)).await.expect(StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn refuses_to_publish_unfinished_documents(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let mut unfinished = profile("Jane", &[]);
    unfinished["nodes"][HEADING]["content"] = json!([]);
    let created = app
        .create_draft(&jane, None, &unfinished)
        .await
        .expect(StatusCode::CREATED);
    assert_eq!(created.body["diagnostics"].as_array().unwrap().len(), 1);

    let draft = draft_id(&created);
    app.publish_draft(&jane, &draft, 1)
        .await
        .expect(StatusCode::BAD_REQUEST);

    assert_eq!(app.count("profile_documents").await, 0);
    assert_eq!(app.count("document_drafts").await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_the_content_language_with_the_document(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let create = |language: &str| json!({ "kind": "profile", "language": language, "document": profile("Jane", &[]) });
    for language in ["xx", "", "deutsch"] {
        app.write(Method::POST, "/api/v1/drafts", &jane, &create(language))
            .await
            .expect_error(StatusCode::BAD_REQUEST, "invalid_language");
    }
    let created = app
        .write(Method::POST, "/api/v1/drafts", &jane, &create("PT-br"))
        .await
        .expect(StatusCode::CREATED);
    assert_eq!(created.body["draft"]["language"], "pt-BR");
    let path = format!("/api/v1/drafts/{}", draft_id(&created));
    let save = |version: i64, language: Option<&str>| {
        let mut body = json!({ "version": version, "document": profile("Jane", &[]) });
        if let Some(language) = language {
            body["language"] = json!(language);
        }
        body
    };
    let changed = app
        .write(Method::PUT, &path, &jane, &save(1, Some("zh-Hant")))
        .await
        .expect(StatusCode::OK);
    assert_eq!(changed.body["draft"]["version"], 2);
    let kept = app
        .write(Method::PUT, &path, &jane, &save(2, None))
        .await
        .expect(StatusCode::OK);
    assert_eq!(kept.body["draft"]["language"], "zh-Hant");
    let published = app
        .publish_draft(&jane, &draft_id(&created), 3)
        .await
        .expect(StatusCode::OK);
    assert_eq!(published.body["profile_document"]["language"], "zh-Hant");
    let public = app.read(JANE_DOCUMENT, None).await;
    assert_eq!(public.body["profile_document"]["language"], "zh-Hant");

    let next = app
        .create_draft(&jane, Some(&published.revision()), &profile("Next", &[]))
        .await
        .expect(StatusCode::CREATED);
    assert_eq!(next.body["draft"]["language"], "zh-Hant");
    let public = app.read(JANE_DOCUMENT, None).await;
    assert_eq!(public.title(), "Jane");
}

#[sqlx::test(migrations = "../migrations")]
async fn allows_unknown_content_only_if_the_current_document_contains_it(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let widget = with_widget(profile("Jane", &[]), "Why?");
    let created = app
        .create_draft(&jane, None, &widget)
        .await
        .expect(StatusCode::CREATED);
    app.publish_draft(&jane, &draft_id(&created), 1)
        .await
        .expect_error(StatusCode::BAD_REQUEST, "unknown_content");
    let path = format!("/api/v1/drafts/{}", draft_id(&created));
    app.write(
        Method::PUT,
        &path,
        &jane,
        &json!({ "version": 1, "document": profile("Jane", &[]) }),
    )
    .await
    .expect(StatusCode::OK);
    let revision = app
        .publish_draft(&jane, &draft_id(&created), 2)
        .await
        .expect(StatusCode::OK)
        .revision();
    sqlx::query("UPDATE profile_documents SET document = $1")
        .bind(&widget)
        .execute(&app.pool)
        .await
        .unwrap();

    let changed = with_widget(profile("Jane", &[]), "Who?");
    let created = app
        .create_draft(&jane, Some(&revision), &changed)
        .await
        .expect(StatusCode::CREATED);
    app.publish_draft(&jane, &draft_id(&created), 1)
        .await
        .expect_error(StatusCode::BAD_REQUEST, "unknown_content");
    let path = format!("/api/v1/drafts/{}", draft_id(&created));
    app.write(
        Method::PUT,
        &path,
        &jane,
        &json!({ "version": 1, "document": with_widget(profile("Renamed", &[]), "Why?") }),
    )
    .await
    .expect(StatusCode::OK);
    let renamed = app
        .publish_draft(&jane, &draft_id(&created), 2)
        .await
        .expect(StatusCode::OK);
    assert_eq!(renamed.title(), "Renamed");
}

#[sqlx::test(migrations = "../migrations")]
async fn never_appears_among_articles(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let revision = app
        .publish(&jane, None, &profile("Jane", &[]))
        .await
        .revision();

    let articles = app.read("/api/v1/articles", None).await;
    assert_eq!(articles.body["articles"], json!([]));
    app.read("/api/v1/articles/random", None)
        .await
        .expect(StatusCode::NOT_FOUND);
    app.read(&format!("/api/v1/articles/{revision}"), None)
        .await
        .expect(StatusCode::NOT_FOUND);
    assert_eq!(app.count("article_revisions").await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn media_is_public_only_while_a_public_use_exists(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let replaced = app.insert_image(&jane).await;
    let avatar = app.insert_image(&jane).await;
    let shared = app.insert_image(&jane).await;
    app.set_avatar(&jane, 1, Some(avatar)).await;
    app.publish_article(&jane, "article", &[shared]).await;

    let all = [replaced, avatar, shared];
    let created = app
        .create_draft(&jane, None, &profile("Jane", &all))
        .await
        .expect(StatusCode::CREATED);
    assert!(!app.is_public(replaced).await);
    let first = app
        .publish_draft(&jane, &draft_id(&created), 1)
        .await
        .expect(StatusCode::OK)
        .revision();
    for media in all {
        assert!(app.is_public(media).await);
    }
    let listed = app.read("/api/v1/media", None).await;
    let listed = listed.body["media"].as_array().unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["id"], json!(shared.to_string()));

    app.set_visibility(&jane, "private")
        .await
        .expect(StatusCode::NO_CONTENT);
    assert!(!app.is_public(replaced).await);
    assert!(app.is_public(avatar).await);
    assert!(app.is_public(shared).await);
    let metadata = format!("/api/v1/media/{replaced}");
    app.read(&metadata, None)
        .await
        .expect(StatusCode::NOT_FOUND);

    app.set_avatar(&jane, 2, None).await;
    assert!(!app.is_public(avatar).await);
    app.set_visibility(&jane, "public")
        .await
        .expect(StatusCode::NO_CONTENT);
    for media in all {
        assert!(app.is_public(media).await);
    }

    app.set_avatar(&jane, 3, Some(replaced)).await;
    app.set_avatar(&jane, 4, None).await;
    assert!(app.is_public(replaced).await);

    app.publish(&jane, Some(&first), &profile("Jane", &[avatar]))
        .await
        .expect(StatusCode::OK);
    assert!(!app.is_public(replaced).await);
    assert!(app.is_public(avatar).await);
    assert!(app.is_public(shared).await);
    assert_eq!(app.count("profile_document_media").await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn only_media_used_by_articles_is_reusable_by_other_accounts(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let image = app.insert_image(&jane).await;
    app.publish(&jane, None, &profile("Jane", &[image]))
        .await
        .expect(StatusCode::OK);
    assert!(app.is_public(image).await);

    let johns = profile("John", &[image]);
    app.create_draft(&john, None, &johns)
        .await
        .expect_media_error(StatusCode::BAD_REQUEST, "unavailable_media", image);

    app.publish_article(&jane, "article", &[image]).await;
    app.publish(&john, None, &johns)
        .await
        .expect(StatusCode::OK);
    app.set_visibility(&john, "private")
        .await
        .expect(StatusCode::NO_CONTENT);
    app.set_visibility(&jane, "private")
        .await
        .expect(StatusCode::NO_CONTENT);
    assert!(app.is_public(image).await);
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_only_released_and_processed_media(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let unreleased = app.insert_media(&jane, "ready", false).await;
    let created = app
        .create_draft(&jane, None, &profile("Jane", &[unreleased]))
        .await
        .expect(StatusCode::CREATED);
    app.publish_draft(&jane, &draft_id(&created), 1)
        .await
        .expect_media_error(StatusCode::CONFLICT, "media_not_released", unreleased);
    assert_eq!(app.count("profile_documents").await, 0);
    assert_eq!(app.count("document_drafts").await, 1);

    let pending = app.insert_media(&jane, "pending", false).await;
    app.write(
        Method::PUT,
        &format!("/api/v1/drafts/{}", draft_id(&created)),
        &jane,
        &json!({ "version": 1, "document": profile("Jane", &[pending]) }),
    )
    .await
    .expect(StatusCode::OK);
    app.publish_draft(&jane, &draft_id(&created), 2)
        .await
        .expect_media_error(StatusCode::CONFLICT, "media_not_ready", pending);
}

#[sqlx::test(migrations = "../migrations")]
async fn background_images_follow_the_rules_of_figures(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let with_background = |media: Uuid| {
        let mut document = profile("Jane", &[]);
        document["nodes"][ROOT]["style"] =
            json!({ "background": { "image": { "media": media, "fit": "tile" } } });
        document
    };

    let unreleased = app.insert_media(&john, "ready", false).await;
    let created = app
        .create_draft(&john, None, &with_background(unreleased))
        .await
        .expect(StatusCode::CREATED);
    assert_eq!(app.count("document_draft_media").await, 1);
    app.publish_draft(&john, &draft_id(&created), 1)
        .await
        .expect_media_error(StatusCode::CONFLICT, "media_not_released", unreleased);

    let image = app.insert_image(&jane).await;
    app.publish(&jane, None, &with_background(image))
        .await
        .expect(StatusCode::OK);
    assert!(app.is_public(image).await);
    app.set_visibility(&jane, "private")
        .await
        .expect(StatusCode::NO_CONTENT);
    assert!(!app.is_public(image).await);
    app.remove_media(image).await;
    app.set_visibility(&jane, "public")
        .await
        .expect_media_error(StatusCode::BAD_REQUEST, "unavailable_media", image);
}

#[sqlx::test(migrations = "../migrations")]
async fn checks_media_again_before_a_withdrawn_document_returns(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let image = app.insert_image(&jane).await;
    let other = app.insert_image(&jane).await;
    app.publish(&jane, None, &profile("Jane", &[image, other]))
        .await
        .expect(StatusCode::OK);
    app.set_visibility(&jane, "private")
        .await
        .expect(StatusCode::NO_CONTENT);

    sqlx::query("UPDATE media SET released_at = NULL WHERE id = $1")
        .bind(image)
        .execute(&app.pool)
        .await
        .unwrap();
    app.set_visibility(&jane, "public")
        .await
        .expect_media_error(StatusCode::CONFLICT, "media_not_released", image);
    assert!(!app.is_public(other).await);
    app.read(JANE_DOCUMENT, None)
        .await
        .expect(StatusCode::NOT_FOUND);

    sqlx::query("UPDATE media SET released_at = now() WHERE id = $1")
        .bind(image)
        .execute(&app.pool)
        .await
        .unwrap();
    app.remove_media(image).await;
    app.set_visibility(&jane, "public")
        .await
        .expect_media_error(StatusCode::BAD_REQUEST, "unavailable_media", image);
    let own = app.read(OWN_DOCUMENT, Some(&jane)).await;
    assert_eq!(own.visibility(), "private");
}

#[sqlx::test(migrations = "../migrations")]
async fn removed_media_does_not_block_editing_a_public_document(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let image = app.insert_image(&jane).await;
    let other = app.insert_image(&jane).await;
    let revision = app
        .publish(&jane, None, &profile("Jane", &[image]))
        .await
        .revision();
    app.remove_media(image).await;
    app.remove_media(other).await;

    app.create_draft(&jane, Some(&revision), &profile("Edited", &[image, other]))
        .await
        .expect_media_error(StatusCode::BAD_REQUEST, "unavailable_media", other);
    let article =
        json!({ "kind": "article", "document": document("article", "Article", &[image]) });
    app.write(Method::POST, "/api/v1/drafts", &jane, &article)
        .await
        .expect_media_error(StatusCode::BAD_REQUEST, "unavailable_media", image);
    let edited = app
        .publish(&jane, Some(&revision), &profile("Edited", &[image]))
        .await
        .expect(StatusCode::OK);
    assert_eq!(edited.title(), "Edited");

    app.set_visibility(&jane, "private")
        .await
        .expect(StatusCode::NO_CONTENT);
    app.publish(&jane, Some(&edited.revision()), &profile("Again", &[image]))
        .await
        .expect_media_error(StatusCode::BAD_REQUEST, "unavailable_media", image);
}

#[sqlx::test(migrations = "../migrations")]
async fn media_of_a_stored_document_cannot_be_deleted(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let image = app.insert_image(&jane).await;
    let revision = app
        .publish(&jane, None, &profile("Jane", &[image]))
        .await
        .revision();
    let path = format!("/api/v1/media/{image}");
    let delete = || app.write(Method::DELETE, &path, &jane, &Value::Null);

    delete()
        .await
        .expect_error(StatusCode::CONFLICT, "media_published");
    app.set_visibility(&jane, "private")
        .await
        .expect(StatusCode::NO_CONTENT);
    let in_use = delete()
        .await
        .expect_error(StatusCode::CONFLICT, "media_in_use");
    assert_eq!(
        in_use.body["error"]["details"],
        json!({ "draft_ids": [], "profile_document": true })
    );
    app.delete_document(&jane, &revision)
        .await
        .expect(StatusCode::NO_CONTENT);
    delete().await.expect(StatusCode::NO_CONTENT);
}

#[sqlx::test(migrations = "../migrations")]
async fn deletion_does_not_remove_a_concurrently_published_document(pool: PgPool) {
    let app = Arc::new(TestApp::new(pool));
    let jane = Arc::new(app.sign_in("jane").await);
    let base = app
        .publish(&jane, None, &profile("Base", &[]))
        .await
        .revision();
    let created = app
        .create_draft(&jane, Some(&base), &profile("Draft", &[]))
        .await
        .expect(StatusCode::CREATED);

    let mut blocker = app.pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM profiles WHERE identity_id = $1 FOR UPDATE")
        .bind(jane.user_id)
        .execute(&mut *blocker)
        .await
        .unwrap();
    let publication = {
        let (app, jane) = (Arc::clone(&app), Arc::clone(&jane));
        let draft = draft_id(&created);
        tokio::spawn(async move { app.publish_draft(&jane, &draft, 1).await })
    };
    app.wait_for_lock_waiters(1).await;
    let deletion = {
        let (app, jane, base) = (Arc::clone(&app), Arc::clone(&jane), base.clone());
        tokio::spawn(async move { app.delete_document(&jane, &base).await })
    };
    app.wait_for_lock_waiters(2).await;
    blocker.commit().await.unwrap();

    publication.await.unwrap().expect(StatusCode::OK);
    deletion
        .await
        .unwrap()
        .expect_error(StatusCode::CONFLICT, "revision_conflict");
    let own = app.read(OWN_DOCUMENT, Some(&jane)).await;
    assert_eq!(own.title(), "Draft");
}

#[sqlx::test(migrations = "../migrations")]
async fn repeats_publications_after_the_limit_is_exhausted(pool: PgPool) {
    let drafts = DraftConfig {
        save_limit: 2,
        ..DraftConfig::default()
    };
    let app = TestApp::with_drafts(pool, &drafts);
    let jane = app.sign_in("jane").await;
    let created = app
        .create_draft(&jane, None, &profile("Jane", &[]))
        .await
        .expect(StatusCode::CREATED);
    let draft = draft_id(&created);
    let published = app
        .publish_draft(&jane, &draft, 1)
        .await
        .expect(StatusCode::OK);

    app.create_draft(&jane, None, &profile("Next", &[]))
        .await
        .expect_error(StatusCode::TOO_MANY_REQUESTS, "rate_limited");
    let repeated = app
        .publish_draft(&jane, &draft, 1)
        .await
        .expect(StatusCode::OK);
    assert_eq!(repeated.body, published.body);
}

async fn block_row(
    pool: &PgPool,
    query: &'static str,
    id: Uuid,
) -> sqlx::Transaction<'static, sqlx::Postgres> {
    let mut blocker = pool.begin().await.unwrap();
    sqlx::query(query)
        .bind(id)
        .execute(&mut *blocker)
        .await
        .unwrap();
    blocker
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_publications_of_one_draft_publish_once(pool: PgPool) {
    let app = Arc::new(TestApp::new(pool));
    let jane = Arc::new(app.sign_in("jane").await);
    let created = app
        .create_draft(&jane, None, &profile("Jane", &[]))
        .await
        .expect(StatusCode::CREATED);
    let draft = draft_id(&created);

    let blocker = block_row(
        &app.pool,
        "SELECT 1 FROM document_drafts WHERE id = $1 FOR UPDATE",
        Uuid::parse_str(&draft).unwrap(),
    )
    .await;
    let publications: Vec<_> = (0..2)
        .map(|_| {
            let (app, jane, draft) = (Arc::clone(&app), Arc::clone(&jane), draft.clone());
            tokio::spawn(async move { app.publish_draft(&jane, &draft, 1).await })
        })
        .collect();
    app.wait_for_lock_waiters(2).await;
    blocker.commit().await.unwrap();

    let mut revisions = Vec::new();
    for publication in publications {
        let published = publication.await.unwrap().expect(StatusCode::OK);
        revisions.push(published.revision());
    }
    assert_eq!(revisions[0], revisions[1]);
    assert_eq!(app.count("profile_draft_publications").await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_the_language_saved_together_with_the_document(pool: PgPool) {
    let app = Arc::new(TestApp::new(pool));
    let jane = Arc::new(app.sign_in("jane").await);
    let created = app
        .create_draft(&jane, None, &profile("Jane", &[]))
        .await
        .expect(StatusCode::CREATED);
    let draft = draft_id(&created);

    let mut save = app.pool.begin().await.unwrap();
    for statement in [
        "UPDATE document_drafts SET version = 2 WHERE id = $1",
        "UPDATE profile_drafts SET language = 'de' WHERE draft_id = $1",
    ] {
        sqlx::query(statement)
            .bind(Uuid::parse_str(&draft).unwrap())
            .execute(&mut *save)
            .await
            .unwrap();
    }
    let publication = {
        let (app, jane) = (Arc::clone(&app), Arc::clone(&jane));
        tokio::spawn(async move { app.publish_draft(&jane, &draft, 2).await })
    };
    app.wait_for_lock_waiters(1).await;
    save.commit().await.unwrap();

    let published = publication.await.unwrap().expect(StatusCode::OK);
    assert_eq!(published.body["profile_document"]["language"], "de");
}

#[sqlx::test(migrations = "../migrations")]
async fn media_deletion_waits_for_a_concurrent_publication(pool: PgPool) {
    let app = Arc::new(TestApp::new(pool));
    let jane = Arc::new(app.sign_in("jane").await);
    let image = app.insert_image(&jane).await;
    let created = app
        .create_draft(&jane, None, &profile("Jane", &[image]))
        .await
        .expect(StatusCode::CREATED);

    let blocker = block_row(
        &app.pool,
        "SELECT 1 FROM media WHERE id = $1 FOR UPDATE",
        image,
    )
    .await;
    let publication = {
        let (app, jane) = (Arc::clone(&app), Arc::clone(&jane));
        let draft = draft_id(&created);
        tokio::spawn(async move { app.publish_draft(&jane, &draft, 1).await })
    };
    app.wait_for_lock_waiters(1).await;
    let deletion = {
        let (app, jane) = (Arc::clone(&app), Arc::clone(&jane));
        let path = format!("/api/v1/media/{image}");
        tokio::spawn(async move { app.write(Method::DELETE, &path, &jane, &Value::Null).await })
    };
    app.wait_for_lock_waiters(2).await;
    blocker.commit().await.unwrap();

    publication.await.unwrap().expect(StatusCode::OK);
    deletion
        .await
        .unwrap()
        .expect_error(StatusCode::CONFLICT, "media_published");
    assert!(app.is_public(image).await);
}

#[sqlx::test(migrations = "../migrations")]
async fn avatar_changes_and_withdrawals_agree_on_shared_media(pool: PgPool) {
    let app = Arc::new(TestApp::new(pool));
    let jane = Arc::new(app.sign_in("jane").await);
    let image = app.insert_image(&jane).await;
    app.publish(&jane, None, &profile("Jane", &[image]))
        .await
        .expect(StatusCode::OK);
    app.set_avatar(&jane, 1, Some(image)).await;

    let blocker = block_row(
        &app.pool,
        "SELECT 1 FROM profiles WHERE identity_id = $1 FOR UPDATE",
        jane.user_id.as_uuid(),
    )
    .await;
    let avatar = {
        let (app, jane) = (Arc::clone(&app), Arc::clone(&jane));
        tokio::spawn(async move { app.set_avatar(&jane, 2, None).await })
    };
    let withdrawal = {
        let (app, jane) = (Arc::clone(&app), Arc::clone(&jane));
        tokio::spawn(async move { app.set_visibility(&jane, "private").await })
    };
    app.wait_for_lock_waiters(2).await;
    blocker.commit().await.unwrap();

    avatar.await.unwrap();
    withdrawal.await.unwrap().expect(StatusCode::NO_CONTENT);
    assert!(!app.is_public(image).await);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_media_public_that_an_article_publishes_during_a_withdrawal(pool: PgPool) {
    let app = Arc::new(TestApp::new(pool));
    let jane = Arc::new(app.sign_in("jane").await);
    let image = app.insert_image(&jane).await;
    app.publish_article(&jane, "article", &[]).await;
    app.publish(&jane, None, &profile("Jane", &[image]))
        .await
        .expect(StatusCode::OK);

    let mut article = app.pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM media WHERE id = $1 FOR NO KEY UPDATE")
        .bind(image)
        .execute(&mut *article)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO article_revision_media (revision_id, media_id)
         SELECT head_revision_id, $1 FROM articles",
    )
    .bind(image)
    .execute(&mut *article)
    .await
    .unwrap();
    let withdrawal = {
        let (app, jane) = (Arc::clone(&app), Arc::clone(&jane));
        tokio::spawn(async move { app.set_visibility(&jane, "private").await })
    };
    app.wait_for_lock_waiters(1).await;
    article.commit().await.unwrap();

    withdrawal.await.unwrap().expect(StatusCode::NO_CONTENT);
    assert!(app.is_public(image).await);
}

#[sqlx::test(migrations = "../migrations")]
async fn cleans_up_expired_publication_receipts(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let first = app
        .publish(&jane, None, &profile("First", &[]))
        .await
        .revision();
    app.publish(&jane, Some(&first), &profile("Second", &[]))
        .await
        .expect(StatusCode::OK);
    sqlx::query(
        "UPDATE profile_draft_publications SET published_at = now() - interval '8 days'
         WHERE revision_id = $1",
    )
    .bind(Uuid::parse_str(&first).unwrap())
    .execute(&app.pool)
    .await
    .unwrap();

    assert_eq!(clean_up_publication_receipts(&app.pool).await.unwrap(), 1);
    assert_eq!(app.count("profile_draft_publications").await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn every_draft_needs_a_binding_of_its_kind(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let created = app
        .create_draft(&jane, None, &profile("Jane", &[]))
        .await
        .expect(StatusCode::CREATED);
    let draft = Uuid::parse_str(&draft_id(&created)).unwrap();

    let unbound = sqlx::query("DELETE FROM profile_drafts WHERE draft_id = $1")
        .bind(draft)
        .execute(&app.pool)
        .await;
    assert!(unbound.is_err());
    let article_binding = sqlx::query(
        "INSERT INTO article_drafts (draft_id, kind, owner_id) VALUES ($1, 'article', $2)",
    )
    .bind(draft)
    .bind(jane.user_id)
    .execute(&app.pool)
    .await;
    assert!(article_binding.is_err());
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_the_height_of_free_layouts(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;

    let revision = app
        .publish(
            &jane,
            None,
            &free_profile(MAX_CANVAS_HEIGHT, MAX_CANVAS_HEIGHT),
        )
        .await
        .expect(StatusCode::OK)
        .revision();

    for document in [
        free_profile(400, MAX_CANVAS_HEIGHT + 1),
        free_profile(MAX_CANVAS_HEIGHT + 1, 400),
    ] {
        let response = app
            .reject_publication(&jane, Some(&revision), &document, "canvas_too_tall")
            .await;
        assert_eq!(response.body["error"]["details"]["location"], ROOT);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn lets_a_taller_stored_document_shrink_but_not_grow(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let mut revision = app
        .publish(&jane, None, &profile("Jane", &[]))
        .await
        .expect(StatusCode::OK)
        .revision();
    sqlx::query("UPDATE profile_documents SET document = $1")
        .bind(free_profile(30_000, 25_000))
        .execute(&app.pool)
        .await
        .unwrap();

    app.set_visibility(&jane, "private")
        .await
        .expect(StatusCode::NO_CONTENT);
    app.set_visibility(&jane, "public")
        .await
        .expect(StatusCode::NO_CONTENT);

    for (compact, wide) in [(30_000, 25_000), (22_000, 21_000)] {
        revision = app
            .publish(&jane, Some(&revision), &free_profile(compact, wide))
            .await
            .expect(StatusCode::OK)
            .revision();
    }
    for (compact, wide) in [(22_000, 21_001), (22_001, 21_000)] {
        app.reject_publication(
            &jane,
            Some(&revision),
            &free_profile(compact, wide),
            "canvas_too_tall",
        )
        .await;
    }
}
