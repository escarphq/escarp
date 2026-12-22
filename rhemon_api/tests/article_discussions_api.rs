// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{net::SocketAddr, num::NonZeroUsize, sync::Arc, time::Duration};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{
        HeaderMap, Method, Request, StatusCode,
        header::{
            CACHE_CONTROL, CONTENT_TYPE, COOKIE, ETAG, IF_NONE_MATCH, LOCATION, RETRY_AFTER,
            SET_COOKIE,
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
    config::{ArticleConfig, EmailVerificationConfig, RegistrationConfig, SessionConfig},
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
const COMMENTS_PER_TEN_MINUTES: usize = 10;
const COMMENTS_PER_DAY: usize = 100;
const EDITS_PER_TEN_MINUTES: usize = 30;
const CREATION_ATTEMPTS_PER_TEN_MINUTES: usize = 60;
const PREVIEWED_REPLIES: usize = 3;
const THREADS_PER_PAGE: usize = 25;
const RESTRICT_VIOLATION: &str = "23001";
const SECRET: &str = "Zanzibar";

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";

fn document(title: &str) -> Value {
    json!({
        "schema": 1,
        "root": ROOT,
        "nodes": {
            ROOT: { "type": "article", "children": [HEADING] },
            HEADING: { "type": "heading", "content": [{ "type": "text", "text": title }] }
        }
    })
}

fn paragraph(text: &str) -> Value {
    json!([{ "type": "paragraph", "content": [{ "type": "text", "text": text }] }])
}

fn comment_path(id: &str) -> String {
    format!("/api/v1/comments/{id}")
}

struct Session {
    user_id: IdentityId,
    cookie: String,
    csrf_token: String,
}

#[derive(Debug)]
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

    fn id(&self) -> String {
        self.body["id"].as_str().unwrap().to_owned()
    }

    fn comment_ids(&self) -> Vec<String> {
        ids(&self.body["comments"])
    }
}

fn ids(comments: &Value) -> Vec<String> {
    comments
        .as_array()
        .unwrap()
        .iter()
        .map(|comment| comment["id"].as_str().unwrap().to_owned())
        .collect()
}

#[derive(Clone)]
struct TestApp {
    router: Router,
    pool: PgPool,
    _register_directory: Arc<tempfile::TempDir>,
}

impl TestApp {
    fn new(pool: PgPool) -> Self {
        Self::build(pool, true)
    }

    fn without_register(pool: PgPool) -> Self {
        Self::build(pool, false)
    }

    fn build(pool: PgPool, has_register: bool) -> Self {
        let register_directory = tempfile::tempdir().unwrap();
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
        );
        let state = if has_register {
            let register = RedactionRegister::local(register_directory.path(), VALIDITY).unwrap();
            state.with_redaction_register(Arc::new(register))
        } else {
            state
        };
        Self {
            router: build_router(state),
            pool,
            _register_directory: Arc::new(register_directory),
        }
    }

    async fn dispatch(&self, mut request: Request<Body>) -> ApiResponse {
        let peer = SocketAddr::new(CLIENT.parse().unwrap(), 50_000);
        request.extensions_mut().insert(ConnectInfo(peer));
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        ApiResponse {
            status,
            headers,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        }
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        session: Option<&Session>,
        with_csrf_token: bool,
        body: Option<Value>,
    ) -> ApiResponse {
        let mut builder = Request::builder().method(method).uri(path);
        if let Some(session) = session {
            builder = builder.header(COOKIE, &session.cookie);
            if with_csrf_token {
                builder = builder.header(CSRF_HEADER, &session.csrf_token);
            }
        }
        let request = match body {
            Some(body) => builder
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string())),
            None => builder.body(Body::empty()),
        };
        self.dispatch(request.unwrap()).await
    }

    async fn write(
        &self,
        method: Method,
        path: &str,
        session: &Session,
        body: Option<Value>,
    ) -> ApiResponse {
        self.send(method, path, Some(session), true, body).await
    }

    async fn read(&self, path: &str) -> ApiResponse {
        self.send(Method::GET, path, None, false, None).await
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

        let login = json!({ "identifier": username, "password": PASSWORD });
        let response = self
            .send(Method::POST, "/api/v1/auth/login", None, false, Some(login))
            .await
            .expect(StatusCode::OK);
        let cookie = response.headers[SET_COOKIE].to_str().unwrap();
        Session {
            user_id,
            cookie: cookie.split(';').next().unwrap().to_owned(),
            csrf_token: response.body["csrf_token"].as_str().unwrap().to_owned(),
        }
    }

    async fn sign_in_administrator(&self, username: &str) -> Session {
        let session = self.sign_in(username).await;
        grant_administrator(&self.pool, username).await.unwrap();
        session
    }

    async fn create_article(&self, session: &Session, slug: &str) -> String {
        let body = json!({
            "slug": slug,
            "language": "en",
            "summary": "",
            "document": document(slug),
            "licence": {
                "key": rhemon_api::licences::CURRENT_LICENCE_KEY,
                "terms_version": rhemon_api::licences::CURRENT_TERMS_VERSION
            }
        });
        self.write(Method::POST, "/api/v1/articles", session, Some(body))
            .await
            .expect(StatusCode::CREATED)
            .id()
    }

    async fn post_comment(&self, session: &Session, article: &str, body: Value) -> ApiResponse {
        self.write(
            Method::POST,
            &format!("/api/v1/articles/{article}/discussion/comments"),
            session,
            Some(body),
        )
        .await
    }

    async fn comment(
        &self,
        session: &Session,
        article: &str,
        parent: Option<&str>,
        text: &str,
    ) -> String {
        let body = json!({ "id": Uuid::now_v7(), "body": paragraph(text), "parent_id": parent });
        self.post_comment(session, article, body)
            .await
            .expect(StatusCode::CREATED)
            .id()
    }

    async fn edit(&self, session: &Session, id: &str, text: &str, version: i64) -> ApiResponse {
        let body = json!({ "body": paragraph(text), "version": version });
        self.write(Method::PATCH, &comment_path(id), session, Some(body))
            .await
    }

    async fn delete(&self, session: &Session, id: &str) -> ApiResponse {
        self.write(Method::DELETE, &comment_path(id), session, None)
            .await
    }

    async fn remove(&self, session: &Session, id: &str, erase: bool) -> ApiResponse {
        self.write(
            Method::POST,
            &format!("{}/removal", comment_path(id)),
            session,
            Some(json!({ "erase": erase })),
        )
        .await
    }

    async fn restore(&self, session: &Session, id: &str) -> ApiResponse {
        self.write(
            Method::DELETE,
            &format!("{}/removal", comment_path(id)),
            session,
            None,
        )
        .await
    }

    async fn moderation_list(&self, session: &Session, query: &str) -> ApiResponse {
        let path = format!("/api/v1/comments{query}");
        self.send(Method::GET, &path, Some(session), false, None)
            .await
    }

    async fn moderation_view(&self, session: &Session, id: &str) -> ApiResponse {
        self.send(
            Method::GET,
            &format!("{}/moderation", comment_path(id)),
            Some(session),
            false,
            None,
        )
        .await
    }

    async fn discussion(&self, article: &str, query: &str) -> ApiResponse {
        self.read(&format!("/api/v1/articles/{article}/discussion{query}"))
            .await
            .expect(StatusCode::OK)
    }

    async fn replies(&self, id: &str, query: &str) -> ApiResponse {
        self.read(&format!("{}/replies{query}", comment_path(id)))
            .await
            .expect(StatusCode::OK)
    }

    async fn insert_comment(
        &self,
        author: IdentityId,
        article: &str,
        parent: Option<Uuid>,
        age: &str,
    ) -> Result<Uuid, sqlx::Error> {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO article_comments
                 (id, article_id, parent_id, parent_author_id, author_identity_id, body, created_at)
             VALUES (
                 $1,
                 $2,
                 $3,
                 (SELECT author_identity_id FROM article_comments WHERE id = $3),
                 $4,
                 $5,
                 date_trunc('hour', now()) - $6::interval
             )",
        )
        .bind(id)
        .bind(Uuid::parse_str(article).unwrap())
        .bind(parent)
        .bind(author)
        .bind(paragraph("Stored"))
        .bind(age)
        .execute(&self.pool)
        .await?;
        Ok(id)
    }

    async fn insert_recent_comments(
        &self,
        author: IdentityId,
        article: &str,
        count: usize,
        age: &str,
    ) {
        sqlx::query(
            "INSERT INTO article_comments
                 (id, article_id, author_identity_id, deletion, deleted_at, created_at)
             SELECT gen_random_uuid(), $1, $2, 'author', now(), now() - $3::interval
             FROM generate_series(1, $4)",
        )
        .bind(Uuid::parse_str(article).unwrap())
        .bind(author)
        .bind(age)
        .bind(i32::try_from(count).unwrap())
        .execute(&self.pool)
        .await
        .unwrap();
    }

    async fn stored_body(&self, id: &str) -> Option<Value> {
        sqlx::query_scalar("SELECT body FROM article_comments WHERE id = $1")
            .bind(Uuid::parse_str(id).unwrap())
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn moderation_events(&self) -> Vec<(String, String, Uuid, Value)> {
        sqlx::query_as(
            "SELECT action, target_type, target_id, details
             FROM audit_log_entries
             WHERE action LIKE 'comment.%'
             ORDER BY id",
        )
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_comments_and_replies(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let article = app.create_article(&jane, "maps").await;

    let empty = app.discussion("en:maps", "").await;
    assert_eq!(
        empty.body,
        json!({
            "article": {
                "id": article,
                "language": "en",
                "slug": "maps",
                "title": "maps",
                "title_redacted": false,
                "text_kind": "article"
            },
            "comments": [],
            "next_cursor": null
        })
    );
    assert_eq!(empty.headers[CACHE_CONTROL], "public, max-age=60");

    let id = Uuid::now_v7().to_string();
    let created = app
        .post_comment(
            &jane,
            "en:maps",
            json!({ "id": id, "body": paragraph("First"), "parent_id": null }),
        )
        .await
        .expect(StatusCode::CREATED);
    assert_eq!(created.headers[LOCATION], comment_path(&id).as_str());
    assert_eq!(created.headers[CACHE_CONTROL], "no-store");
    assert_eq!(
        created.body,
        json!({
            "id": id,
            "article_id": article,
            "parent_id": null,
            "author": { "id": jane.user_id, "username": "jane" },
            "body": paragraph("First"),
            "version": 1,
            "created_at": created.body["created_at"],
            "edited_at": null,
            "deleted": null
        })
    );

    let second = app.comment(&john, &article, None, "Second").await;
    let reply = app.comment(&john, &article, Some(&id), "One").await;
    let later_reply = app.comment(&jane, &article, Some(&id), "Two").await;

    let discussion = app.discussion(&article, "").await;
    assert_eq!(discussion.headers[CACHE_CONTROL], "public, no-cache");
    assert_eq!(discussion.comment_ids(), [second.clone(), id.clone()]);
    let threads = &discussion.body["comments"];
    assert_eq!(threads[0]["reply_count"], 0);
    assert_eq!(threads[0]["replies"], json!([]));
    assert_eq!(threads[1]["reply_count"], 2);
    assert_eq!(threads[1]["body"], paragraph("First"));
    assert_eq!(threads[1]["replies_next_cursor"], Value::Null);
    assert_eq!(
        ids(&threads[1]["replies"]),
        [reply.clone(), later_reply.clone()]
    );
    assert_eq!(threads[1]["replies"][0]["parent_id"], id.as_str());
    assert_eq!(
        app.replies(&id, "").await.comment_ids(),
        [reply, later_reply]
    );

    let single = app.read(&comment_path(&id)).await.expect(StatusCode::OK);
    assert_eq!(single.body, created.body);
    let cached = Request::get(comment_path(&id))
        .header(IF_NONE_MATCH, &single.headers[ETAG])
        .body(Body::empty())
        .unwrap();
    app.dispatch(cached).await.expect(StatusCode::NOT_MODIFIED);
}

#[sqlx::test(migrations = "../migrations")]
async fn answers_unknown_articles_and_comments_with_not_found(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let unknown = Uuid::now_v7().to_string();
    let body = json!({ "id": Uuid::now_v7(), "body": paragraph("Hello") });

    for article in [unknown.as_str(), "en:missing", "Not An Article"] {
        let encoded = article.replace(' ', "%20");
        app.post_comment(&jane, &encoded, body.clone())
            .await
            .expect_error(StatusCode::NOT_FOUND, "not_found");
        app.read(&format!("/api/v1/articles/{encoded}/discussion"))
            .await
            .expect_error(StatusCode::NOT_FOUND, "not_found");
    }
    for id in [unknown.as_str(), "not-a-comment"] {
        for path in [comment_path(id), format!("{}/replies", comment_path(id))] {
            app.read(&path)
                .await
                .expect_error(StatusCode::NOT_FOUND, "not_found");
        }
        app.edit(&jane, id, "Hello", 1)
            .await
            .expect_error(StatusCode::NOT_FOUND, "not_found");
        app.delete(&jane, id)
            .await
            .expect_error(StatusCode::NOT_FOUND, "not_found");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_a_session_and_the_csrf_token_for_changes(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("alice").await;
    let article = app.create_article(&admin, "maps").await;
    let id = app.comment(&admin, &article, None, "Stays").await;
    let path = comment_path(&id);
    let removal = format!("{path}/removal");
    let create = format!("/api/v1/articles/{article}/discussion/comments");
    let changes = [
        (
            Method::POST,
            &create,
            Some(json!({ "id": Uuid::now_v7(), "body": paragraph("No") })),
        ),
        (
            Method::PATCH,
            &path,
            Some(json!({ "body": paragraph("No"), "version": 1 })),
        ),
        (Method::DELETE, &path, None),
        (Method::POST, &removal, Some(json!({ "erase": true }))),
        (Method::DELETE, &removal, None),
    ];

    for (method, path, body) in changes {
        app.send(method.clone(), path, None, false, body.clone())
            .await
            .expect_error(StatusCode::UNAUTHORIZED, "unauthenticated");
        app.send(method, path, Some(&admin), false, body)
            .await
            .expect_error(StatusCode::FORBIDDEN, "csrf_token_invalid");
    }
    app.read(&format!("{path}/moderation"))
        .await
        .expect_error(StatusCode::UNAUTHORIZED, "unauthenticated");

    let discussion = app.discussion(&article, "").await;
    assert_eq!(discussion.comment_ids(), [id]);
    assert_eq!(discussion.body["comments"][0]["body"], paragraph("Stays"));
}

#[sqlx::test(migrations = "../migrations")]
async fn validates_comments(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = app.create_article(&jane, "maps").await;
    let linked = |href: &str| {
        json!([{ "type": "paragraph", "content": [{
            "type": "text", "text": "link", "marks": [{ "type": "link", "href": href }]
        }] }])
    };

    for body in [
        json!("<b>html</b>"),
        json!([]),
        paragraph(" \u{200B}"),
        paragraph("hidden\u{202E}"),
        paragraph(&"a".repeat(5001)),
        linked("javascript:alert(1)"),
        linked("https://jane:secret@example.org/"),
        json!([{ "type": "html", "content": [] }]),
        json!([{ "type": "paragraph", "content": [{ "type": "script", "text": "a" }] }]),
    ] {
        let rejected = app
            .post_comment(
                &jane,
                &article,
                json!({ "id": Uuid::now_v7(), "body": body }),
            )
            .await
            .expect_error(StatusCode::BAD_REQUEST, "invalid_comment");
        assert_eq!(
            rejected.body["error"]["details"],
            json!({ "field": "body" })
        );
    }
    let version_4 = "9c5b94b1-35ad-49bb-b118-8e8fc24abf80";
    let rejected = app
        .post_comment(
            &jane,
            &article,
            json!({ "id": version_4, "body": paragraph("a") }),
        )
        .await
        .expect_error(StatusCode::BAD_REQUEST, "invalid_comment");
    assert_eq!(rejected.body["error"]["details"], json!({ "field": "id" }));

    for request in [
        json!({ "body": paragraph("a") }),
        json!({ "id": "x", "body": paragraph("a") }),
        json!({ "id": Uuid::now_v7(), "body": paragraph("a"), "author": "john" }),
    ] {
        app.post_comment(&jane, &article, request)
            .await
            .expect_error(StatusCode::BAD_REQUEST, "invalid_request_body");
    }
    app.post_comment(
        &jane,
        &article,
        json!({ "id": Uuid::now_v7(), "body": paragraph(&"a".repeat(64 * 1024)) }),
    )
    .await
    .expect_error(StatusCode::PAYLOAD_TOO_LARGE, "request_body_too_large");
    assert!(app.discussion(&article, "").await.comment_ids().is_empty());

    let markup = "<script>alert(1)</script>";
    let id = app.comment(&jane, &article, None, markup).await;
    app.edit(&jane, &id, "\u{0007}", 1)
        .await
        .expect_error(StatusCode::BAD_REQUEST, "invalid_comment");
    assert_eq!(app.stored_body(&id).await, Some(paragraph(markup)));
}

#[sqlx::test(migrations = "../migrations")]
async fn stores_and_returns_the_canonical_body(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = app.create_article(&jane, "maps").await;
    let id = Uuid::now_v7().to_string();
    let submitted = json!([
        { "type": "paragraph", "content": [
            { "type": "text", "text": "a", "marks": [{ "type": "strong" }, { "type": "emphasis" }] },
            { "type": "text", "text": "b", "marks": [{ "type": "emphasis" }, { "type": "strong" }] }
        ] },
        { "type": "paragraph", "content": [] },
        { "type": "list", "ordered": true, "items": [
            { "content": [{ "type": "text", "text": "one", "marks": [] }] }
        ] }
    ]);
    let canonical = json!([
        { "type": "paragraph", "content": [
            { "type": "text", "text": "ab", "marks": [{ "type": "emphasis" }, { "type": "strong" }] }
        ] },
        { "type": "list", "ordered": true, "items": [
            { "content": [{ "type": "text", "text": "one" }] }
        ] }
    ]);

    let created = app
        .post_comment(&jane, &article, json!({ "id": id, "body": submitted }))
        .await
        .expect(StatusCode::CREATED);

    assert_eq!(created.body["body"], canonical);
    assert_eq!(app.stored_body(&id).await, Some(canonical.clone()));
    let unchanged = app
        .write(
            Method::PATCH,
            &comment_path(&id),
            &jane,
            Some(json!({ "body": submitted, "version": 1 })),
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(unchanged.body["version"], 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn allows_replies_only_to_top_level_comments_of_the_article(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = app.create_article(&jane, "maps").await;
    let other_article = app.create_article(&jane, "globes").await;
    let top = app.comment(&jane, &article, None, "Top").await;
    let reply = app.comment(&jane, &article, Some(&top), "Reply").await;
    let elsewhere = app.comment(&jane, &other_article, None, "Elsewhere").await;
    let unknown = Uuid::now_v7().to_string();

    for parent in [&reply, &elsewhere, &unknown] {
        let body =
            json!({ "id": Uuid::now_v7(), "body": paragraph("Nested"), "parent_id": parent });
        app.post_comment(&jane, &article, body)
            .await
            .expect_error(StatusCode::BAD_REQUEST, "invalid_parent");
    }
    for parent in [&reply, &elsewhere] {
        let parent = Uuid::parse_str(parent).unwrap();
        let rejected = app
            .insert_comment(jane.user_id, &article, Some(parent), "0")
            .await
            .unwrap_err();
        assert!(
            rejected
                .as_database_error()
                .unwrap()
                .is_foreign_key_violation()
        );
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn repeats_creations_without_duplicates(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let article = app.create_article(&jane, "maps").await;
    let other_article = app.create_article(&jane, "globes").await;
    let parent = app.comment(&jane, &article, None, "Parent").await;
    let id = Uuid::now_v7();
    let request = json!({ "id": id, "body": paragraph(SECRET), "parent_id": null });

    let created = app
        .post_comment(&jane, &article, request.clone())
        .await
        .expect(StatusCode::CREATED);
    for _ in 0..COMMENTS_PER_TEN_MINUTES {
        let repeated = app
            .post_comment(&jane, "en:maps", request.clone())
            .await
            .expect(StatusCode::OK);
        assert_eq!(repeated.body, created.body);
    }

    let other_body = json!({ "id": id, "body": paragraph("Other") });
    let other_parent = json!({ "id": id, "body": paragraph(SECRET), "parent_id": parent });
    for (session, article, request) in [
        (&jane, &article, other_body),
        (&jane, &article, other_parent),
        (&jane, &other_article, request.clone()),
        (&john, &article, request.clone()),
    ] {
        let conflict = app
            .post_comment(session, article, request)
            .await
            .expect_error(StatusCode::CONFLICT, "comment_conflict");
        assert_eq!(conflict.body["error"]["details"], Value::Null);
        let text = conflict.body.to_string();
        assert!(!text.contains(SECRET) && !text.contains("jane"));
    }
    assert_eq!(app.discussion(&article, "").await.comment_ids().len(), 2);
}

#[sqlx::test(migrations = "../migrations")]
async fn edits_own_comments_with_optimistic_locking(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let article = app.create_article(&jane, "maps").await;
    let first = app.comment(&jane, &article, None, "First").await;
    let second = app.comment(&john, &article, None, "Second").await;

    let unchanged = app
        .edit(&jane, &first, "First", 1)
        .await
        .expect(StatusCode::OK);
    assert_eq!(unchanged.body["version"], 1);
    assert_eq!(unchanged.body["edited_at"], Value::Null);

    let edited = app
        .edit(&jane, &first, "Better", 1)
        .await
        .expect(StatusCode::OK);
    assert_eq!(edited.body["body"], paragraph("Better"));
    assert_eq!(edited.body["version"], 2);
    assert!(edited.body["edited_at"].is_string());
    assert_eq!(edited.headers[CACHE_CONTROL], "no-store");

    let stale = app
        .edit(&jane, &first, "Lost", 1)
        .await
        .expect_error(StatusCode::CONFLICT, "comment_conflict");
    assert_eq!(
        stale.body["error"]["details"],
        json!({ "current_version": 2 })
    );
    app.edit(&john, &first, "Foreign", 2)
        .await
        .expect_error(StatusCode::NOT_FOUND, "not_found");
    app.delete(&john, &first)
        .await
        .expect_error(StatusCode::NOT_FOUND, "not_found");

    let discussion = app.discussion(&article, "").await;
    assert_eq!(discussion.comment_ids(), [second, first]);
    assert_eq!(discussion.body["comments"][1]["body"], paragraph("Better"));
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_edits_per_account(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = app.create_article(&jane, "maps").await;
    let id = app.comment(&jane, &article, None, "Same").await;

    for _ in 0..EDITS_PER_TEN_MINUTES {
        app.edit(&jane, &id, "Same", 1).await.expect(StatusCode::OK);
    }
    let limited = app
        .edit(&jane, &id, "Same", 1)
        .await
        .expect_error(StatusCode::TOO_MANY_REQUESTS, "rate_limited");
    assert!(limited.headers.contains_key(RETRY_AFTER));
}

#[sqlx::test(migrations = "../migrations")]
async fn own_deletion_erases_the_text_and_keeps_answered_threads(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let article = app.create_article(&john, "maps").await;
    let answered = app.comment(&jane, &article, None, SECRET).await;
    let unanswered = app.comment(&jane, &article, None, SECRET).await;
    let first_reply = app.comment(&jane, &article, Some(&answered), SECRET).await;
    let last_reply = app.comment(&john, &article, Some(&answered), "Kept").await;

    for id in [&answered, &unanswered, &first_reply] {
        app.delete(&jane, id).await.expect(StatusCode::NO_CONTENT);
        app.delete(&jane, id).await.expect(StatusCode::NO_CONTENT);
        assert_eq!(app.stored_body(id).await, None);
    }

    let discussion = app.discussion(&article, "").await;
    assert_eq!(discussion.comment_ids(), std::slice::from_ref(&answered));
    let placeholder = &discussion.body["comments"][0];
    assert_eq!(placeholder["deleted"], "author");
    assert_eq!(placeholder["author"], Value::Null);
    assert_eq!(placeholder["body"], Value::Null);
    assert_eq!(placeholder["reply_count"], 1);
    assert_eq!(
        ids(&placeholder["replies"]),
        std::slice::from_ref(&last_reply)
    );
    for id in [&answered, &unanswered, &first_reply] {
        let single = app.read(&comment_path(id)).await.expect(StatusCode::OK);
        assert_eq!(single.body["deleted"], "author");
        assert_eq!(single.body["body"], Value::Null);
        assert_eq!(single.body["author"], Value::Null);
    }

    app.edit(&jane, &answered, "Back", 1)
        .await
        .expect_error(StatusCode::CONFLICT, "comment_deleted");
    app.post_comment(
        &john,
        &article,
        json!({ "id": Uuid::now_v7(), "body": paragraph("Late"), "parent_id": answered }),
    )
    .await
    .expect_error(StatusCode::CONFLICT, "parent_deleted");
    app.post_comment(
        &jane,
        &article,
        json!({ "id": unanswered, "body": paragraph(SECRET) }),
    )
    .await
    .expect_error(StatusCode::CONFLICT, "comment_conflict");
    let revived =
        sqlx::query("UPDATE article_comments SET body = '[]', deletion = NULL, deleted_at = NULL")
            .execute(&app.pool)
            .await;
    let rejection = revived.unwrap_err();
    assert_eq!(
        rejection.as_database_error().unwrap().code().as_deref(),
        Some(RESTRICT_VIOLATION)
    );

    app.delete(&john, &last_reply)
        .await
        .expect(StatusCode::NO_CONTENT);
    assert!(app.discussion(&article, "").await.comment_ids().is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn moderators_remove_and_restore_comments(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("alice").await;
    let jane = app.sign_in("jane").await;
    let article = app.create_article(&jane, "maps").await;
    let id = app.comment(&jane, &article, None, SECRET).await;

    app.remove(&jane, &id, false)
        .await
        .expect_error(StatusCode::FORBIDDEN, "permission_denied");
    app.restore(&jane, &id)
        .await
        .expect_error(StatusCode::FORBIDDEN, "permission_denied");
    app.moderation_view(&jane, &id)
        .await
        .expect_error(StatusCode::FORBIDDEN, "permission_denied");
    let unknown = Uuid::now_v7().to_string();
    app.remove(&admin, &unknown, false)
        .await
        .expect_error(StatusCode::NOT_FOUND, "not_found");
    assert!(app.moderation_events().await.is_empty());

    for _ in 0..2 {
        let removed = app.remove(&admin, &id, false).await.expect(StatusCode::OK);
        assert_eq!(removed.body["deleted"], "moderator");
        assert_eq!(removed.body["body"], Value::Null);
        assert_eq!(removed.body["author"], Value::Null);
    }
    app.edit(&jane, &id, "Again", 1)
        .await
        .expect_error(StatusCode::CONFLICT, "comment_deleted");
    app.moderation_view(&jane, &id)
        .await
        .expect_error(StatusCode::FORBIDDEN, "permission_denied");
    let view = app
        .moderation_view(&admin, &id)
        .await
        .expect(StatusCode::OK);
    assert_eq!(view.headers[CACHE_CONTROL], "private, no-store");
    assert_eq!(view.body["body"], paragraph(SECRET));
    assert_eq!(view.body["author"]["username"], "jane");
    assert_eq!(view.body["deleted"], "moderator");
    assert!(view.body["deleted_at"].is_string());

    for _ in 0..2 {
        let restored = app.restore(&admin, &id).await.expect(StatusCode::OK);
        assert_eq!(restored.body["deleted"], Value::Null);
        assert_eq!(restored.body["body"], paragraph(SECRET));
    }
    app.remove(&admin, &id, false).await.expect(StatusCode::OK);
    for _ in 0..2 {
        app.remove(&admin, &id, true).await.expect(StatusCode::OK);
    }
    assert_eq!(app.stored_body(&id).await, None);
    app.restore(&admin, &id)
        .await
        .expect_error(StatusCode::CONFLICT, "comment_erased");

    let target = Uuid::parse_str(&id).unwrap();
    let removed = |erased: bool| {
        let details = json!({ "article_id": article, "author_id": jane.user_id, "erased": erased });
        (
            "comment.removed".to_owned(),
            "comment".to_owned(),
            target,
            details,
        )
    };
    let restored = (
        "comment.restored".to_owned(),
        "comment".to_owned(),
        target,
        json!({ "article_id": article, "author_id": jane.user_id }),
    );
    assert_eq!(
        app.moderation_events().await,
        [removed(false), restored, removed(false), removed(true)]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_comments_for_the_moderation_team(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("alice").await;
    let jane = app.sign_in("jane").await;
    let bob = app.sign_in("bob").await;
    let maps = app.create_article(&jane, "maps").await;
    let rivers = app.create_article(&bob, "rivers").await;
    let long_text = "river ".repeat(300);
    let first = app
        .comment(&jane, &maps, None, "First   visible comment")
        .await;
    let long = app.comment(&bob, &rivers, None, long_text.trim_end()).await;
    let removed = app.comment(&jane, &maps, None, SECRET).await;
    let erased = app.comment(&jane, &maps, None, SECRET).await;
    let reply = app.comment(&bob, &maps, Some(&first), "Agreed").await;
    let withdrawn = app.comment(&bob, &rivers, None, SECRET).await;
    app.remove(&admin, &removed, false)
        .await
        .expect(StatusCode::OK);
    app.remove(&admin, &erased, true)
        .await
        .expect(StatusCode::OK);
    app.delete(&bob, &withdrawn)
        .await
        .expect(StatusCode::NO_CONTENT);
    sqlx::query(
        "UPDATE article_comments SET created_at = (
             SELECT created_at FROM article_comments WHERE id = $1
         )
         WHERE id = $2",
    )
    .bind(Uuid::parse_str(&first).unwrap())
    .bind(Uuid::parse_str(&long).unwrap())
    .execute(&app.pool)
    .await
    .unwrap();

    app.read("/api/v1/comments")
        .await
        .expect_error(StatusCode::UNAUTHORIZED, "unauthenticated");
    app.moderation_list(&jane, "")
        .await
        .expect_error(StatusCode::FORBIDDEN, "permission_denied");

    let all = app.moderation_list(&admin, "").await.expect(StatusCode::OK);
    assert_eq!(all.headers[CACHE_CONTROL], "private, no-store");
    assert_eq!(
        all.comment_ids(),
        [&withdrawn, &reply, &erased, &removed, &long, &first].map(String::clone)
    );
    assert_eq!(all.body["next_cursor"], Value::Null);
    assert!(!all.body.to_string().contains(SECRET));
    let by_id = |id: &str| {
        all.body["comments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|comment| comment["id"] == id)
            .unwrap()
            .clone()
    };

    let visible = by_id(&first);
    assert_eq!(visible["state"], "visible");
    assert_eq!(visible["excerpt"], "First visible comment");
    assert_eq!(visible["excerpt_truncated"], false);
    assert_eq!(by_id(&withdrawn)["deleted"], "author");
    assert_eq!(by_id(&withdrawn)["state"], "erased");
    assert_eq!(visible["deleted"], Value::Null);
    assert_eq!(visible["deleted_at"], Value::Null);
    assert_eq!(
        visible["author"],
        json!({ "id": jane.user_id, "username": "jane" })
    );
    assert_eq!(visible["article"]["id"], maps);
    assert_eq!(visible["article"]["slug"], "maps");
    assert_eq!(visible["article"]["language"], "en");
    assert_eq!(by_id(&reply)["parent_id"], first);

    let shortened = by_id(&long);
    assert_eq!(shortened["excerpt_truncated"], true);
    let excerpt = shortened["excerpt"].as_str().unwrap();
    assert!(excerpt.chars().count() <= 200, "{excerpt}");
    assert!(long_text.starts_with(excerpt));

    for (id, state) in [(&removed, "removed"), (&erased, "erased")] {
        let hidden = by_id(id);
        assert_eq!(hidden["state"], state);
        assert_eq!(hidden["deleted"], "moderator");
        assert!(hidden["deleted_at"].is_string());
        assert_eq!(hidden["excerpt"], Value::Null);
        assert_eq!(hidden["excerpt_truncated"], Value::Null);
        assert_eq!(hidden["author"]["username"], "jane");
    }

    let filtered = [
        ("?state=visible".to_owned(), vec![&reply, &long, &first]),
        ("?state=removed".to_owned(), vec![&removed]),
        ("?state=erased".to_owned(), vec![&withdrawn, &erased]),
        (
            "?article=en:maps".to_owned(),
            vec![&reply, &erased, &removed, &first],
        ),
        (format!("?article={rivers}"), vec![&withdrawn, &long]),
        (
            format!("?author={}", bob.user_id.as_uuid()),
            vec![&withdrawn, &reply, &long],
        ),
        (
            format!(
                "?article=en:maps&state=visible&author={}",
                jane.user_id.as_uuid()
            ),
            vec![&first],
        ),
    ];
    for (query, expected) in filtered {
        let page = app
            .moderation_list(&admin, &query)
            .await
            .expect(StatusCode::OK);
        let expected: Vec<String> = expected.into_iter().cloned().collect();
        assert_eq!(page.comment_ids(), expected, "{query}");
    }

    let mut paged = Vec::new();
    let mut query = "?limit=1".to_owned();
    loop {
        let page = app
            .moderation_list(&admin, &query)
            .await
            .expect(StatusCode::OK);
        paged.extend(page.comment_ids());
        let Some(cursor) = page.body["next_cursor"].as_str() else {
            break;
        };
        query = format!("?limit=1&cursor={cursor}");
    }
    assert_eq!(paged, all.comment_ids());

    app.moderation_list(&admin, "?article=en:nowhere")
        .await
        .expect_error(StatusCode::NOT_FOUND, "not_found");
    for (query, code) in [
        ("?state=hidden", "invalid_query"),
        ("?author=jane", "invalid_query"),
        ("?article=", "invalid_query"),
        ("?limit=0", "invalid_limit"),
        ("?cursor=later", "invalid_cursor"),
    ] {
        app.moderation_list(&admin, query)
            .await
            .expect_error(StatusCode::BAD_REQUEST, code);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn authors_erase_their_removed_comments_for_good(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("alice").await;
    let jane = app.sign_in("jane").await;
    let article = app.create_article(&jane, "maps").await;
    let removed = app.comment(&jane, &article, None, SECRET).await;
    let deleted = app.comment(&jane, &article, None, SECRET).await;
    app.remove(&admin, &removed, false)
        .await
        .expect(StatusCode::OK);

    for id in [&removed, &deleted] {
        app.delete(&jane, id).await.expect(StatusCode::NO_CONTENT);
        assert_eq!(app.stored_body(id).await, None);
        app.restore(&admin, id)
            .await
            .expect_error(StatusCode::CONFLICT, "comment_erased");
    }

    let view = app
        .moderation_view(&admin, &removed)
        .await
        .expect(StatusCode::OK);
    assert_eq!(view.body["deleted"], "moderator");
    assert_eq!(view.body["body"], Value::Null);
    let unchanged = app
        .remove(&admin, &deleted, true)
        .await
        .expect(StatusCode::OK);
    assert_eq!(unchanged.body["deleted"], "author");
    assert_eq!(app.moderation_events().await.len(), 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn public_responses_never_contain_deleted_text_or_authors(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("alice").await;
    let jane = app.sign_in("jane").await;
    let article = app.create_article(&admin, "maps").await;
    let removed = app.comment(&jane, &article, None, SECRET).await;
    let removed_reply = app.comment(&jane, &article, Some(&removed), SECRET).await;
    let deleted = app.comment(&jane, &article, None, SECRET).await;
    for parent in [&removed, &deleted] {
        app.comment(&admin, &article, Some(parent), "Visible").await;
    }
    for id in [&removed, &removed_reply] {
        app.remove(&admin, id, false).await.expect(StatusCode::OK);
    }
    app.delete(&jane, &deleted)
        .await
        .expect(StatusCode::NO_CONTENT);

    let mut paths = vec![
        format!("/api/v1/articles/{article}/discussion"),
        "/api/v1/articles/en:maps/discussion".to_owned(),
    ];
    for id in [&removed, &removed_reply, &deleted] {
        paths.push(comment_path(id));
        paths.push(format!("{}/replies", comment_path(id)));
    }
    for path in &paths {
        for session in [None, Some(&jane), Some(&admin)] {
            let response = app
                .send(Method::GET, path, session, false, None)
                .await
                .expect(StatusCode::OK);
            let text = response.body.to_string();
            assert!(
                !text.contains(SECRET) && !text.contains("jane"),
                "{path}: {text}"
            );
        }
    }
    let audit_log = app
        .send(Method::GET, "/api/v1/audit-log", Some(&admin), false, None)
        .await
        .expect(StatusCode::OK);
    assert!(!audit_log.body.to_string().contains(SECRET));
    assert_eq!(app.discussion(&article, "").await.comment_ids().len(), 2);
    assert_eq!(app.replies(&removed, "").await.comment_ids().len(), 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_comments_per_account(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let article = app.create_article(&jane, "maps").await;
    let new_comment = || json!({ "id": Uuid::now_v7(), "body": paragraph("More") });
    app.insert_recent_comments(
        jane.user_id,
        &article,
        COMMENTS_PER_TEN_MINUTES - 1,
        "4 minutes",
    )
    .await;

    let (first, second, third) = tokio::join!(
        app.post_comment(&jane, &article, new_comment()),
        app.post_comment(&jane, &article, new_comment()),
        app.post_comment(&jane, &article, new_comment()),
    );
    let (created, limited): (Vec<_>, Vec<_>) = [first, second, third]
        .into_iter()
        .partition(|response| response.status == StatusCode::CREATED);
    assert_eq!(created.len(), 1);
    for response in limited {
        let response =
            response.expect_error(StatusCode::TOO_MANY_REQUESTS, "comment_limit_exceeded");
        let retry_after: u64 = response.headers[RETRY_AFTER]
            .to_str()
            .unwrap()
            .parse()
            .unwrap();
        assert!((300..=360).contains(&retry_after), "{retry_after}");
    }

    app.insert_recent_comments(john.user_id, &article, COMMENTS_PER_DAY, "23 hours")
        .await;
    let limited = app
        .post_comment(&john, &article, new_comment())
        .await
        .expect_error(StatusCode::TOO_MANY_REQUESTS, "comment_limit_exceeded");
    let retry_after: u64 = limited.headers[RETRY_AFTER]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!((3_500..=3_600).contains(&retry_after), "{retry_after}");

    for _ in 1..CREATION_ATTEMPTS_PER_TEN_MINUTES {
        app.post_comment(&john, &article, new_comment())
            .await
            .expect_error(StatusCode::TOO_MANY_REQUESTS, "comment_limit_exceeded");
    }
    app.post_comment(&john, &article, new_comment())
        .await
        .expect_error(StatusCode::TOO_MANY_REQUESTS, "rate_limited");
}

#[sqlx::test(migrations = "../migrations")]
async fn pages_through_comments_with_equal_timestamps(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = app.create_article(&jane, "maps").await;
    let mut threads = Vec::new();
    for _ in 0..5 {
        let id = app
            .insert_comment(jane.user_id, &article, None, "2 hours")
            .await
            .unwrap();
        threads.push(id);
    }
    let late_identifier = app
        .insert_comment(jane.user_id, &article, None, "3 hours")
        .await
        .unwrap();
    let mut replies = Vec::new();
    for _ in 0..PREVIEWED_REPLIES + 3 {
        let id = app
            .insert_comment(jane.user_id, &article, Some(threads[0]), "1 hour")
            .await
            .unwrap();
        replies.push(id);
    }
    threads.sort_unstable_by(|first, second| second.cmp(first));
    threads.push(late_identifier);
    replies.sort_unstable();
    let threads: Vec<String> = threads.iter().map(Uuid::to_string).collect();
    let replies: Vec<String> = replies.iter().map(Uuid::to_string).collect();

    let mut listed = Vec::new();
    let mut query = "?limit=2".to_owned();
    let mut thread = Value::Null;
    loop {
        let page = app.discussion("en:maps", &query).await;
        listed.extend(page.comment_ids());
        for comment in page.body["comments"].as_array().unwrap() {
            if comment["reply_count"] != 0 {
                thread = comment.clone();
            }
        }
        let Some(cursor) = page.body["next_cursor"].as_str() else {
            break;
        };
        query = format!("?limit=2&cursor={cursor}");
    }
    assert_eq!(listed, threads);

    assert_eq!(thread["reply_count"], replies.len());
    assert_eq!(ids(&thread["replies"]), replies[..PREVIEWED_REPLIES]);
    let parent = thread["id"].as_str().unwrap();
    let cursor = thread["replies_next_cursor"].as_str().unwrap();
    let rest = app
        .replies(parent, &format!("?limit=2&cursor={cursor}"))
        .await;
    assert_eq!(
        rest.comment_ids(),
        replies[PREVIEWED_REPLIES..PREVIEWED_REPLIES + 2]
    );
    let cursor = rest.body["next_cursor"].as_str().unwrap();
    let last = app
        .replies(parent, &format!("?limit=2&cursor={cursor}"))
        .await;
    assert_eq!(last.comment_ids(), replies[PREVIEWED_REPLIES + 2..]);
    assert_eq!(last.body["next_cursor"], Value::Null);

    for (path, limit) in [
        ("/api/v1/articles/en:maps/discussion".to_owned(), 25),
        (format!("{}/replies", comment_path(parent)), 100),
    ] {
        app.read(&format!("{path}?cursor=1.x"))
            .await
            .expect_error(StatusCode::BAD_REQUEST, "invalid_cursor");
        app.read(&format!("{path}?limit={limit}"))
            .await
            .expect(StatusCode::OK);
        app.read(&format!("{path}?limit={}", limit + 1))
            .await
            .expect_error(StatusCode::BAD_REQUEST, "invalid_limit");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn bounds_the_comments_of_one_discussion_response(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = app.create_article(&jane, "maps").await;
    for _ in 0..THREADS_PER_PAGE + 1 {
        let thread = app
            .insert_comment(jane.user_id, &article, None, "2 hours")
            .await
            .unwrap();
        for _ in 0..PREVIEWED_REPLIES + 1 {
            app.insert_comment(jane.user_id, &article, Some(thread), "1 hour")
                .await
                .unwrap();
        }
    }

    let page = app.discussion(&article, "").await;

    let threads = page.body["comments"].as_array().unwrap();
    assert_eq!(threads.len(), THREADS_PER_PAGE);
    assert!(page.body["next_cursor"].is_string());
    for thread in threads {
        assert_eq!(
            thread["replies"].as_array().unwrap().len(),
            PREVIEWED_REPLIES
        );
        assert!(thread["replies_next_cursor"].is_string());
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn refuses_removals_without_a_takedown_register(pool: PgPool) {
    let app = TestApp::without_register(pool);
    let admin = app.sign_in_administrator("alice").await;
    let jane = app.sign_in("jane").await;
    let article = app.create_article(&jane, "maps").await;
    let id = app.comment(&jane, &article, None, SECRET).await;

    for response in [
        app.delete(&jane, &id).await,
        app.remove(&admin, &id, false).await,
        app.remove(&admin, &id, true).await,
        app.restore(&admin, &id).await,
    ] {
        response.expect_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "redaction_register_unavailable",
        );
    }

    assert_eq!(app.stored_body(&id).await, Some(paragraph(SECRET)));
    assert!(app.moderation_events().await.is_empty());
}
