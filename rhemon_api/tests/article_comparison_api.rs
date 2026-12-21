// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{net::SocketAddr, num::NonZeroUsize, sync::Arc, time::Duration};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{
        HeaderMap, Method, Request, StatusCode,
        header::{CONTENT_TYPE, COOKIE, LOCATION, RETRY_AFTER, SET_COOKIE},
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

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";
const INTRO: &str = "00000000-0000-7000-8000-000000000003";
const PARAGRAPH: &str = "00000000-0000-7000-8000-000000000004";
const FIRST_FIGURE: &str = "00000000-0000-7000-8000-000000000005";
const SECOND_FIGURE: &str = "00000000-0000-7000-8000-000000000006";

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

fn with_figures(mut document: Value, media: &[Uuid]) -> Value {
    for (figure, media) in [FIRST_FIGURE, SECOND_FIGURE].into_iter().zip(media) {
        document["nodes"][figure] = json!({ "type": "figure", "media": media, "alt": "An image" });
        document["nodes"][ROOT]["children"]
            .as_array_mut()
            .unwrap()
            .push(json!(figure));
    }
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
        let register_directory = tempfile::tempdir().unwrap();
        let register = RedactionRegister::local(register_directory.path(), VALIDITY).unwrap();
        let state = AppState::new(
            pool.clone(),
            &RegistrationConfig::default(),
            &EmailVerificationConfig::default(),
            &sessions,
            articles,
            TrustedProxies::default(),
            None,
        )
        .with_redaction_register(Arc::new(register));
        Self {
            router: build_router(state),
            pool,
            _register_directory: register_directory,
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

    async fn post(&self, path: &str, session: &Session, body: &Value) -> ApiResponse {
        self.send_raw(
            Method::POST,
            path,
            Some(session),
            Some(&session.csrf_token),
            Some(confirm_licence(path, body).to_string()),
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
}

impl TestApp {
    async fn create_article(&self, session: &Session, slug: &str) -> ApiResponse {
        let body = json!({
            "slug": slug,
            "language": "en",
            "summary": "Create article",
            "document": document("Rhemon", "First version.")
        });
        let response = self.post("/api/v1/articles", session, &body).await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        response
    }

    async fn publish(
        &self,
        session: &Session,
        article: &str,
        base: &Value,
        document: Value,
    ) -> ApiResponse {
        let response = self
            .post(
                &format!("/api/v1/articles/{article}/revisions"),
                session,
                &json!({ "base_revision_id": base, "summary": "Edit", "document": document }),
            )
            .await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        response
    }

    async fn revision_count(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM article_revisions")
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn insert_media(&self, owner: IdentityId) -> Uuid {
        let id = Uuid::now_v7();
        let mut sha256 = id.as_bytes().to_vec();
        sha256.extend_from_slice(id.as_bytes());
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
        .bind(id)
        .bind(owner.as_uuid())
        .bind(&sha256)
        .execute(&self.pool)
        .await
        .unwrap();
        id
    }

    async fn remove_media(&self, media: Uuid) {
        sqlx::query(
            "UPDATE media SET status = 'removed', removed_at = now(), removal_reason = 'other'
             WHERE id = $1",
        )
        .bind(media)
        .execute(&self.pool)
        .await
        .unwrap();
    }
}

struct Article {
    id: String,
    revisions: Vec<Value>,
}

impl TestApp {
    async fn article_with_versions(
        &self,
        author: &Session,
        slug: &str,
        versions: Vec<Value>,
    ) -> Article {
        let created = self.create_article(author, slug).await;
        let id = created.body["id"].as_str().unwrap().to_owned();
        let mut revisions = vec![created.body["revision"]["id"].clone()];
        for version in versions {
            let base = revisions.last().unwrap().clone();
            let published = self.publish(author, &id, &base, version).await;
            revisions.push(published.body["revision"]["id"].clone());
        }
        Article { id, revisions }
    }

    async fn compare(&self, article: &Article, query: &str) -> ApiResponse {
        self.get(&format!(
            "/api/v1/articles/{}/comparison?{query}",
            article.id
        ))
        .await
    }

    async fn revert(
        &self,
        session: &Session,
        article: &Article,
        revision: usize,
        body: &Value,
    ) -> ApiResponse {
        self.post(&article.revert_path(revision), session, body)
            .await
    }
}

impl TestApp {
    async fn redact(&self, session: &Session, article: &Article, targets: &Value) {
        let mut request = json!({
            "id": Uuid::now_v7(),
            "category": "privacy",
            "case_reference": "T-2027-004",
            "dry_run": true,
            "subject": { "type": "article", "id": article.id },
            "targets": targets
        });
        let preview = self.post("/api/v1/redactions", session, &request).await;
        assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
        request["dry_run"] = json!(false);
        request["confirm_irreversible"] = json!(true);
        request["dry_run_digest"] = preview.body["dry_run_digest"].clone();
        let redacted = self.post("/api/v1/redactions", session, &request).await;
        assert_eq!(redacted.status, StatusCode::CREATED, "{}", redacted.body);
    }
}

impl Article {
    fn revision(&self, index: usize) -> &str {
        self.revisions[index].as_str().unwrap()
    }

    fn head(&self) -> &Value {
        self.revisions.last().unwrap()
    }

    fn revert_path(&self, revision: usize) -> String {
        format!(
            "/api/v1/articles/{}/revisions/{}/revert",
            self.id,
            self.revision(revision)
        )
    }
}

fn change(id: &str, aspect: &str) -> String {
    format!("node:{id}:{aspect}")
}

fn change_ids(response: &ApiResponse) -> Vec<&str> {
    response.body["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|change| change["id"].as_str().unwrap())
        .collect()
}

#[sqlx::test(migrations = "../migrations")]
async fn compares_a_revision_with_its_parent_by_default(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = app.sign_in("alice").await;
    let article = app
        .article_with_versions(&alice, "topic", vec![document("Rhemon", "Second version.")])
        .await;

    let response = app
        .compare(&article, &format!("to={}", article.revision(1)))
        .await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(
        response.body["article"],
        json!({
            "id": article.id, "language": "en", "slug": "topic", "title": "Rhemon",
            "title_redacted": false, "text_kind": "article"
        })
    );
    assert_eq!(response.body["from"]["id"], article.revisions[0]);
    assert_eq!(response.body["to"]["id"], article.revisions[1]);
    assert_eq!(response.body["truncated"], false);
    assert_eq!(response.body["changes"].as_array().unwrap().len(), 1);
    let changed = &response.body["changes"][0];
    assert_eq!(changed["id"], change(INTRO, "content"));
    assert_eq!(changed["target"], "node");
    assert_eq!(changed["target_id"], INTRO);
    assert_eq!(changed["aspect"], "content");
    assert_eq!(changed["action"], "changed");
    assert_eq!(
        changed["text"],
        json!([
            { "operation": "delete", "kind": "text", "text": "First" },
            { "operation": "insert", "kind": "text", "text": "Second" },
            { "operation": "equal", "kind": "text", "text": " version." }
        ])
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn compares_any_two_revisions_of_the_article(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = app.sign_in("alice").await;
    let article = app
        .article_with_versions(
            &alice,
            "topic",
            vec![
                document("Renamed", "First version."),
                document("Rhemon", "First version."),
            ],
        )
        .await;
    let other = app.article_with_versions(&alice, "other", Vec::new()).await;

    let unchanged = app
        .compare(
            &article,
            &format!("from={}&to={}", article.revision(0), article.revision(2)),
        )
        .await;
    let root = app
        .compare(&article, &format!("to={}", article.revision(0)))
        .await;
    let foreign = app
        .compare(
            &article,
            &format!("from={}&to={}", other.revision(0), article.revision(2)),
        )
        .await;
    let foreign_target = app
        .compare(&article, &format!("to={}", other.revision(0)))
        .await;
    let incomplete = app.compare(&article, "").await;

    assert!(change_ids(&unchanged).is_empty());
    assert_eq!(root.body["from"], Value::Null);
    assert_eq!(
        change_ids(&root),
        [
            change(ROOT, "node"),
            change(HEADING, "node"),
            change(INTRO, "node")
        ]
    );
    assert_eq!(foreign.status, StatusCode::NOT_FOUND);
    assert_eq!(foreign_target.status, StatusCode::NOT_FOUND);
    assert_eq!(incomplete.status, StatusCode::BAD_REQUEST);
    assert_eq!(incomplete.error_code(), "invalid_query");
}

#[sqlx::test(migrations = "../migrations")]
async fn reverts_one_revision_and_keeps_the_later_one(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = app.sign_in("alice").await;
    let bob = app.sign_in("bob").await;
    let article = app
        .article_with_versions(
            &alice,
            "topic",
            vec![
                document("Vandalized", "First version."),
                document("Vandalized", "A later correction."),
            ],
        )
        .await;

    let preview = app.get(&article.revert_path(1)).await;
    let reverted = app
        .revert(
            &bob,
            &article,
            1,
            &json!({ "base_revision_id": article.head(), "summary": "Undo" }),
        )
        .await;

    assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
    assert_eq!(preview.body["base_revision_id"], *article.head());
    assert_eq!(
        preview.body["changes"],
        json!([{ "id": change(HEADING, "content"), "status": "applicable", "reason": null }])
    );
    assert_eq!(reverted.status, StatusCode::CREATED, "{}", reverted.body);
    assert!(reverted.location().contains("/revisions/"));
    let revision = &reverted.body["revision"];
    assert_eq!(revision["reverted_revision_id"], article.revisions[1]);
    assert_eq!(revision["restored_from"], Value::Null);
    assert_eq!(revision["parent_id"], *article.head());
    assert_eq!(revision["author"]["username"], "bob");
    assert_eq!(revision["summary"], "Undo");
    assert_eq!(reverted.body["title"], "Rhemon");
    assert_eq!(
        reverted.body["document"],
        app.get(&format!(
            "/api/v1/articles/{}/revisions/{}",
            article.id,
            revision["id"].as_str().unwrap()
        ))
        .await
        .body["document"]
    );
    let expected = document("Rhemon", "A later correction.");
    assert_eq!(reverted.body["document"]["nodes"], expected["nodes"]);

    let again = app
        .revert(
            &bob,
            &article,
            1,
            &json!({ "base_revision_id": revision["id"] }),
        )
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(again.error_code(), "nothing_to_revert");
}

#[sqlx::test(migrations = "../migrations")]
async fn reverts_only_the_selected_changes(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = app.sign_in("alice").await;
    let article = app
        .article_with_versions(&alice, "topic", vec![document("Renamed", "Changed.")])
        .await;

    let reverted = app
        .revert(
            &alice,
            &article,
            1,
            &json!({
                "base_revision_id": article.head(),
                "changes": [change(HEADING, "content")]
            }),
        )
        .await;

    assert_eq!(reverted.status, StatusCode::CREATED, "{}", reverted.body);
    assert_eq!(
        reverted.body["document"]["nodes"],
        document("Rhemon", "Changed.")["nodes"]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn reports_conflicts_without_writing(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = app.sign_in("alice").await;
    let article = app
        .article_with_versions(
            &alice,
            "topic",
            vec![
                document("Renamed", "Changed."),
                document("Renamed", "Changed again."),
            ],
        )
        .await;
    let revisions = app.revision_count().await;

    let conflict = app
        .revert(
            &alice,
            &article,
            1,
            &json!({ "base_revision_id": article.head() }),
        )
        .await;
    let stale = app
        .revert(
            &alice,
            &article,
            1,
            &json!({ "base_revision_id": article.revisions[1] }),
        )
        .await;

    assert_eq!(conflict.status, StatusCode::CONFLICT);
    assert_eq!(conflict.error_code(), "revert_conflict");
    assert_eq!(
        conflict.body["error"]["details"]["changes"],
        json!([{ "id": change(INTRO, "content"), "reason": "changed_since" }])
    );
    assert_eq!(stale.status, StatusCode::CONFLICT);
    assert_eq!(stale.error_code(), "revision_conflict");
    assert_eq!(
        stale.body["error"]["details"]["head_revision_id"],
        *article.head()
    );
    assert_eq!(app.revision_count().await, revisions);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_targets_and_changes(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = app.sign_in("alice").await;
    let article = app
        .article_with_versions(&alice, "topic", vec![document("Rhemon", "Changed.")])
        .await;
    let other = app
        .article_with_versions(&alice, "other", vec![document("Rhemon", "Changed.")])
        .await;
    let base = article.head();

    for changes in [
        json!([]),
        json!(["nonsense"]),
        json!([change(HEADING, "content")]),
        json!([format!("source:{HEADING}")]),
    ] {
        let response = app
            .revert(
                &alice,
                &article,
                1,
                &json!({ "base_revision_id": base, "changes": changes }),
            )
            .await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{changes}");
        assert_eq!(response.error_code(), "invalid_changes", "{changes}");
    }

    let root = app
        .revert(&alice, &article, 0, &json!({ "base_revision_id": base }))
        .await;
    assert_eq!(root.error_code(), "nothing_to_revert");

    let foreign = app
        .post(
            &format!(
                "/api/v1/articles/{}/revisions/{}/revert",
                article.id,
                other.revision(1)
            ),
            &alice,
            &json!({ "base_revision_id": base }),
        )
        .await;
    assert_eq!(foreign.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_a_session_a_csrf_token_and_the_licence(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = app.sign_in("alice").await;
    let bob = app.sign_in("bob").await;
    let article = app
        .article_with_versions(&alice, "topic", vec![document("Rhemon", "Changed.")])
        .await;
    let path = article.revert_path(1);
    let body = json!({ "base_revision_id": article.head() }).to_string();

    let anonymous = app
        .send_raw(Method::POST, &path, None, None, Some(body.clone()))
        .await;
    let without_token = app
        .send_raw(Method::POST, &path, Some(&alice), None, Some(body.clone()))
        .await;
    let without_licence = app
        .send_raw(
            Method::POST,
            &path,
            Some(&bob),
            Some(&bob.csrf_token),
            Some(body),
        )
        .await;

    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    assert_eq!(without_token.status, StatusCode::FORBIDDEN);
    assert_eq!(without_token.error_code(), "csrf_token_invalid");
    assert_eq!(without_licence.status, StatusCode::CONFLICT);
    assert_eq!(without_licence.error_code(), "licence_consent_required");
    assert_eq!(app.revision_count().await, 2);
}

#[sqlx::test(migrations = "../migrations")]
async fn applies_the_publishing_limits(pool: PgPool) {
    let app = TestApp::with_article_config(
        pool,
        &ArticleConfig {
            publish_limit: 2,
            ..ArticleConfig::default()
        },
    );
    let alice = app.sign_in("alice").await;
    let article = app
        .article_with_versions(&alice, "topic", vec![document("Rhemon", "Changed.")])
        .await;

    let limited = app
        .revert(
            &alice,
            &article,
            1,
            &json!({ "base_revision_id": article.head() }),
        )
        .await;

    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(limited.headers.contains_key(RETRY_AFTER));
}

#[sqlx::test(migrations = "../migrations")]
async fn lets_exactly_one_of_two_concurrent_reverts_win(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = app.sign_in("alice").await;
    let bob = app.sign_in("bob").await;
    let article = app
        .article_with_versions(&alice, "topic", vec![document("Rhemon", "Changed.")])
        .await;
    let body = json!({ "base_revision_id": article.head() });

    let (first, second) = tokio::join!(
        app.revert(&alice, &article, 1, &body),
        app.revert(&bob, &article, 1, &body)
    );

    let mut statuses = [first.status, second.status];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::CREATED, StatusCode::CONFLICT]);
    assert_eq!(app.revision_count().await, 3);
}

#[sqlx::test(migrations = "../migrations")]
async fn brings_back_media_only_while_it_is_available(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = app.sign_in("alice").await;
    let bob = app.sign_in("bob").await;
    let returned = app.insert_media(alice.user_id).await;
    let kept = app.insert_media(alice.user_id).await;
    let with_both = with_figures(document("Rhemon", "First version."), &[returned, kept]);
    let mut with_kept = with_both.clone();
    with_kept["nodes"]
        .as_object_mut()
        .unwrap()
        .remove(FIRST_FIGURE);
    with_kept["nodes"][ROOT]["children"] = json!([HEADING, INTRO, SECOND_FIGURE]);
    let article = app
        .article_with_versions(&alice, "topic", vec![with_both.clone(), with_kept])
        .await;
    let body = json!({ "base_revision_id": article.head() });

    app.remove_media(kept).await;
    let reverted = app.revert(&bob, &article, 2, &body).await;
    assert_eq!(reverted.status, StatusCode::CREATED, "{}", reverted.body);
    assert_eq!(reverted.body["document"]["nodes"], with_both["nodes"]);

    let again = app
        .publish(
            &alice,
            &article.id,
            &reverted.body["revision"]["id"],
            document("Rhemon", "Without images."),
        )
        .await;
    app.remove_media(returned).await;
    let removed = app
        .post(
            &format!(
                "/api/v1/articles/{}/revisions/{}/revert",
                article.id,
                again.body["revision"]["id"].as_str().unwrap()
            ),
            &bob,
            &json!({
                "base_revision_id": again.body["revision"]["id"],
                "changes": [change(FIRST_FIGURE, "node")]
            }),
        )
        .await;
    assert_eq!(removed.status, StatusCode::CONFLICT, "{}", removed.body);
    assert_eq!(removed.error_code(), "media_removed");
}

#[sqlx::test(migrations = "../migrations")]
async fn never_shows_or_restores_redacted_content(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = app.sign_in("alice").await;
    grant_administrator(&app.pool, "alice").await.unwrap();
    let article = app
        .article_with_versions(
            &alice,
            "rhemon",
            vec![
                document("Rhemon", "Private address."),
                document("Rhemon", "Clean text."),
            ],
        )
        .await;
    app.redact(
        &alice,
        &article,
        &json!({
            "revisions": [article.revision(1)],
            "elements": [PARAGRAPH],
            "summaries": [article.revision(1)]
        }),
    )
    .await;

    let comparison = app
        .compare(
            &article,
            &format!("from={}&to={}", article.revision(1), article.revision(2)),
        )
        .await;
    assert_eq!(comparison.status, StatusCode::OK, "{}", comparison.body);
    assert!(!comparison.body.to_string().contains("Private"));
    assert_eq!(comparison.body["from"]["summary"], "");
    assert_eq!(comparison.body["from"]["summary_redacted"], true);
    assert!(comparison.body["from"]["redacted_at"].is_string());

    let preview = app.get(&article.revert_path(2)).await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
    let changes = preview.body["changes"].as_array().unwrap();
    assert!(!changes.is_empty());
    assert!(
        changes.iter().any(|change| change["reason"] == "redacted"),
        "{}",
        preview.body
    );

    let refused = app
        .revert(
            &alice,
            &article,
            2,
            &json!({ "base_revision_id": article.head() }),
        )
        .await;
    assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.body);
    assert_eq!(refused.error_code(), "revert_conflict");
    assert_eq!(app.revision_count().await, 3);
}

#[sqlx::test(migrations = "../migrations")]
async fn reverts_after_a_redaction_changed_the_identifiers(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = app.sign_in("alice").await;
    grant_administrator(&app.pool, "alice").await.unwrap();
    let article = app
        .article_with_versions(
            &alice,
            "rhemon",
            vec![
                document("Rhemon", "Clean text."),
                document("Vandalism", "Clean text."),
            ],
        )
        .await;
    app.redact(
        &alice,
        &article,
        &json!({ "revisions": [article.revision(0)], "elements": [PARAGRAPH] }),
    )
    .await;

    let reverted = app
        .revert(
            &alice,
            &article,
            2,
            &json!({ "base_revision_id": article.head() }),
        )
        .await;

    assert_eq!(reverted.status, StatusCode::CREATED, "{}", reverted.body);
    assert_eq!(reverted.body["title"], "Rhemon");
    let text = reverted.body["document"].to_string();
    assert!(text.contains("Clean text."));
    assert!(!text.contains("redact"));
}

#[sqlx::test(migrations = "../migrations")]
async fn reverts_a_revert_and_a_restoration(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = app.sign_in("alice").await;
    let mut article = app
        .article_with_versions(&alice, "rhemon", vec![document("Rhemon", "Second.")])
        .await;
    let publish = async |path: String, article: &mut Article| {
        let body = json!({ "base_revision_id": article.head() });
        let response = app.post(&path, &alice, &body).await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        article
            .revisions
            .push(response.body["revision"]["id"].clone());
        response.body["document"].clone()
    };
    let second = document("Rhemon", "Second.")["nodes"].clone();
    let first = document("Rhemon", "First version.")["nodes"].clone();

    let path = article.revert_path(1);
    assert_eq!(publish(path, &mut article).await["nodes"], first);
    let path = article.revert_path(2);
    assert_eq!(publish(path, &mut article).await["nodes"], second);
    let path = format!(
        "/api/v1/articles/{}/revisions/{}/restore",
        article.id,
        article.revision(0)
    );
    assert_eq!(publish(path, &mut article).await["nodes"], first);
    let path = article.revert_path(4);
    assert_eq!(publish(path, &mut article).await["nodes"], second);
}
