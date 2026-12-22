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
    articles::{
        ArticleLookup, RESTORES_PER_ACCOUNT, RestoreRevisionError, check_restore_preconditions,
    },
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
const SECONDS_PER_DAY: u64 = 24 * 60 * 60;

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

    async fn restore(
        &self,
        session: &Session,
        article: &str,
        revision: &Value,
        body: &Value,
    ) -> ApiResponse {
        let revision = revision.as_str().unwrap();
        self.post(
            &format!("/api/v1/articles/{article}/revisions/{revision}/restore"),
            session,
            body,
        )
        .await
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

    async fn revision_media(&self, revision: &Value) -> Vec<Uuid> {
        sqlx::query_scalar(
            "SELECT media_id FROM article_revision_media WHERE revision_id = $1 ORDER BY media_id",
        )
        .bind(Uuid::parse_str(revision.as_str().unwrap()).unwrap())
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }

    async fn stored_revisions(&self) -> Vec<(Uuid, Option<Uuid>, Option<Uuid>, String, String)> {
        sqlx::query_as(
            "SELECT id, parent_revision_id, restored_from_revision_id, document::text,
                    created_at::text
             FROM article_revisions
             ORDER BY id",
        )
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }

    async fn wait_for_blocked_requests(&self, count: i64) {
        for _ in 0..500 {
            let blocked: i64 = sqlx::query_scalar(
                "SELECT count(*)
                 FROM pg_locks
                 JOIN pg_stat_activity ON pg_stat_activity.pid = pg_locks.pid
                 WHERE NOT pg_locks.granted AND pg_stat_activity.datname = current_database()",
            )
            .fetch_one(&self.pool)
            .await
            .unwrap();
            if blocked >= count {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("the requests did not block on the database locks");
    }

    async fn insert_restorations(&self, article: &Article, count: u32, age: &str) {
        sqlx::query(
            "INSERT INTO article_revisions
                 (id, article_id, parent_revision_id, author_identity_id, summary, schema_version,
                  document, restored_from_revision_id, created_at)
             SELECT gen_random_uuid(), first.article_id, second.id, second.author_identity_id,
                    '', first.schema_version, first.document, first.id,
                    now() - $4::interval
             FROM article_revisions AS first
             JOIN article_revisions AS second ON second.article_id = first.article_id
             CROSS JOIN generate_series(1, $3)
             WHERE first.id = $1 AND second.id = $2",
        )
        .bind(Uuid::parse_str(article.first.as_str().unwrap()).unwrap())
        .bind(Uuid::parse_str(article.second.as_str().unwrap()).unwrap())
        .bind(i32::try_from(count).unwrap())
        .bind(age)
        .execute(&self.pool)
        .await
        .unwrap();
    }
}

fn restore_request(base: &Value) -> Value {
    json!({ "base_revision_id": base })
}

struct Article {
    id: String,
    first: Value,
    second: Value,
}

async fn article_with_two_revisions(app: &TestApp, author: &Session, slug: &str) -> Article {
    let created = app.create_article(author, slug).await;
    let id = created.body["id"].as_str().unwrap().to_owned();
    let first = created.body["revision"]["id"].clone();
    let edited = app
        .publish(
            author,
            &id,
            &first,
            document("Rhemon encyclopedia", "Second version."),
        )
        .await;
    Article {
        id,
        first,
        second: edited.body["revision"]["id"].clone(),
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn restores_an_earlier_revision_as_a_new_one(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let article = article_with_two_revisions(&app, &jane, "rhemon").await;
    let original = app
        .get(&format!(
            "/api/v1/articles/{}/revisions/{}",
            article.id,
            article.first.as_str().unwrap()
        ))
        .await;

    let restored = app
        .restore(
            &john,
            "en:rhemon",
            &article.first,
            &restore_request(&article.second),
        )
        .await;

    assert_eq!(restored.status, StatusCode::CREATED, "{}", restored.body);
    assert_eq!(restored.headers[CACHE_CONTROL], "no-store");
    let new_revision = restored.body["revision"]["id"].as_str().unwrap();
    assert_eq!(
        restored.location(),
        format!("/api/v1/articles/{}/revisions/{new_revision}", article.id)
    );
    assert_eq!(restored.body["revision"]["parent_id"], article.second);
    assert_eq!(restored.body["revision"]["summary"], "");
    assert_eq!(
        restored.body["revision"]["author"],
        json!({ "id": john.user_id.as_uuid(), "username": "john", "kind": "user" })
    );
    assert_eq!(
        restored.body["revision"]["restored_from"],
        json!({
            "revision_id": article.first,
            "created_at": original.body["revision"]["created_at"]
        })
    );
    assert_eq!(restored.body["document"], original.body["document"]);
    assert_eq!(restored.body["title"], "Rhemon");
    assert_eq!(restored.body["slug"], "rhemon");
    assert_eq!(restored.body["language"], "en");

    let fetched = app.get(restored.location()).await;
    assert_eq!(fetched.body, restored.body);
    let current = app.get(&format!("/api/v1/articles/{}", article.id)).await;
    assert_eq!(current.body, restored.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_a_custom_summary(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = article_with_two_revisions(&app, &jane, "rhemon").await;

    let restored = app
        .restore(
            &jane,
            &article.id,
            &article.first,
            &json!({ "base_revision_id": article.second, "summary": "Undo the rename" }),
        )
        .await;

    assert_eq!(restored.status, StatusCode::CREATED, "{}", restored.body);
    assert_eq!(restored.body["revision"]["summary"], "Undo the rename");
}

#[sqlx::test(migrations = "../migrations")]
async fn marks_restored_revisions_in_the_history(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = article_with_two_revisions(&app, &jane, "rhemon").await;
    let restored = app
        .restore(
            &jane,
            &article.id,
            &article.first,
            &restore_request(&article.second),
        )
        .await;
    let first_created_at = app
        .get(&format!(
            "/api/v1/articles/{}/revisions/{}",
            article.id,
            article.first.as_str().unwrap()
        ))
        .await
        .body["revision"]["created_at"]
        .clone();

    let history = app
        .get(&format!("/api/v1/articles/{}/revisions", article.id))
        .await;

    assert_eq!(history.status, StatusCode::OK);
    assert_eq!(history.body["title"], "Rhemon");
    let revisions = history.body["revisions"].as_array().unwrap();
    assert_eq!(revisions.len(), 3);
    assert_eq!(revisions[0]["id"], restored.body["revision"]["id"]);
    assert_eq!(
        revisions[0]["restored_from"],
        json!({ "revision_id": article.first, "created_at": first_created_at })
    );
    assert_eq!(revisions[1]["restored_from"], Value::Null);
    assert_eq!(revisions[2]["restored_from"], Value::Null);

    let listing = app.get("/api/v1/articles").await;
    assert_eq!(
        listing.body["articles"][0]["revision"]["restored_from"]["revision_id"],
        article.first
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn points_to_the_directly_restored_revision(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = article_with_two_revisions(&app, &jane, "rhemon").await;
    let first_restore = app
        .restore(
            &jane,
            &article.id,
            &article.first,
            &restore_request(&article.second),
        )
        .await;
    let restore_revision = first_restore.body["revision"]["id"].clone();
    let edited = app
        .publish(
            &jane,
            &article.id,
            &restore_revision,
            document("Rhemon", "Third version."),
        )
        .await;

    let second_restore = app
        .restore(
            &jane,
            &article.id,
            &restore_revision,
            &restore_request(&edited.body["revision"]["id"]),
        )
        .await;

    assert_eq!(
        second_restore.status,
        StatusCode::CREATED,
        "{}",
        second_restore.body
    );
    assert_eq!(
        second_restore.body["revision"]["restored_from"]["revision_id"],
        restore_revision
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_a_stale_base_with_the_current_head(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = article_with_two_revisions(&app, &jane, "rhemon").await;
    let revisions_before = app.revision_count().await;

    let response = app
        .restore(
            &jane,
            &article.id,
            &article.first,
            &restore_request(&article.first),
        )
        .await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(response.error_code(), "revision_conflict");
    assert_eq!(
        response.body["error"]["details"]["head_revision_id"],
        article.second
    );
    assert_eq!(app.revision_count().await, revisions_before);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_restoring_the_current_revision(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = article_with_two_revisions(&app, &jane, "rhemon").await;

    let response = app
        .restore(
            &jane,
            &article.id,
            &article.second,
            &restore_request(&article.second),
        )
        .await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(response.error_code(), "revision_is_current");
    assert_eq!(app.revision_count().await, 2);
}

#[sqlx::test(migrations = "../migrations")]
async fn answers_not_found_for_unknown_targets(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = article_with_two_revisions(&app, &jane, "rhemon").await;
    let other = article_with_two_revisions(&app, &jane, "other").await;
    let body = restore_request(&article.second);
    let unknown = json!(Uuid::now_v7());

    for (path, revision) in [
        (article.id.as_str(), &unknown),
        (article.id.as_str(), &other.first),
        ("en:missing", &article.first),
        ("00000000-0000-7000-8000-0000000000ff", &article.first),
    ] {
        let response = app.restore(&jane, path, revision, &body).await;
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(response.error_code(), "not_found", "{path}");
    }
    let malformed = app
        .post(
            &format!(
                "/api/v1/articles/{}/revisions/not-a-uuid/restore",
                article.id
            ),
            &jane,
            &body,
        )
        .await;
    assert_eq!(malformed.status, StatusCode::NOT_FOUND);
    assert_eq!(malformed.error_code(), "not_found");
    assert_eq!(app.revision_count().await, 4);
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_a_session_and_its_csrf_token(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = article_with_two_revisions(&app, &jane, "rhemon").await;
    let path = format!(
        "/api/v1/articles/{}/revisions/{}/restore",
        article.id,
        article.first.as_str().unwrap()
    );
    let body = restore_request(&article.second).to_string();

    let anonymous = app
        .send_raw(Method::POST, &path, None, None, Some(body.clone()))
        .await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    assert_eq!(anonymous.error_code(), "unauthenticated");

    for csrf_token in [None, Some("0".repeat(64).as_str())] {
        let forged = app
            .send_raw(
                Method::POST,
                &path,
                Some(&jane),
                csrf_token,
                Some(body.clone()),
            )
            .await;
        assert_eq!(forged.status, StatusCode::FORBIDDEN);
        assert_eq!(forged.error_code(), "csrf_token_invalid");
    }
    assert_eq!(app.revision_count().await, 2);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_request_bodies(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = article_with_two_revisions(&app, &jane, "rhemon").await;

    for body in [
        json!({}),
        json!({ "base_revision_id": "not-a-uuid" }),
        json!({ "base_revision_id": article.second, "document": document("A", "B") }),
    ] {
        let response = app.restore(&jane, &article.id, &article.first, &body).await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(response.error_code(), "invalid_request_body", "{body}");
    }
    let invalid_summary = app
        .restore(
            &jane,
            &article.id,
            &article.first,
            &json!({ "base_revision_id": article.second, "summary": "Line\nbreak" }),
        )
        .await;
    assert_eq!(invalid_summary.status, StatusCode::BAD_REQUEST);
    assert_eq!(invalid_summary.error_code(), "invalid_summary");
    assert_eq!(app.revision_count().await, 2);
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_restorations_per_account_within_a_day(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let article = article_with_two_revisions(&app, &jane, "rhemon").await;
    let mut head = article.second.clone();
    let mut targets = [article.first.clone(), article.second.clone()]
        .into_iter()
        .cycle();

    for _ in 0..RESTORES_PER_ACCOUNT {
        let target = targets.next().unwrap();
        let restored = app
            .restore(&jane, &article.id, &target, &restore_request(&head))
            .await;
        assert_eq!(restored.status, StatusCode::CREATED, "{}", restored.body);
        head = restored.body["revision"]["id"].clone();
    }
    let revisions_before = app.revision_count().await;

    let limited = app
        .restore(
            &jane,
            &article.id,
            &targets.next().unwrap(),
            &restore_request(&head),
        )
        .await;

    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(limited.error_code(), "restore_limit_reached");
    let retry_after: u64 = limited.headers[RETRY_AFTER]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!(retry_after > 0 && retry_after <= SECONDS_PER_DAY);
    assert_eq!(app.revision_count().await, revisions_before);

    let other_account = app
        .restore(
            &john,
            &article.id,
            &targets.next().unwrap(),
            &restore_request(&head),
        )
        .await;
    assert_eq!(
        other_account.status,
        StatusCode::CREATED,
        "{}",
        other_account.body
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn counts_only_restorations_of_the_last_day(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = article_with_two_revisions(&app, &jane, "rhemon").await;
    app.insert_restorations(&article, RESTORES_PER_ACCOUNT, "25 hours")
        .await;

    let restored = app
        .restore(
            &jane,
            &article.id,
            &article.first,
            &restore_request(&article.second),
        )
        .await;
    assert_eq!(restored.status, StatusCode::CREATED, "{}", restored.body);

    app.insert_restorations(&article, RESTORES_PER_ACCOUNT - 1, "23 hours")
        .await;
    let limited = app
        .restore(
            &jane,
            &article.id,
            &article.second,
            &restore_request(&restored.body["revision"]["id"]),
        )
        .await;
    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(limited.error_code(), "restore_limit_reached");
}

#[sqlx::test(migrations = "../migrations")]
async fn applies_the_normal_publishing_limits(pool: PgPool) {
    let app = TestApp::with_article_config(
        pool,
        &ArticleConfig {
            publish_limit: 2,
            ..ArticleConfig::default()
        },
    );
    let jane = app.sign_in("jane").await;
    let article = article_with_two_revisions(&app, &jane, "rhemon").await;

    let limited = app
        .restore(
            &jane,
            &article.id,
            &article.first,
            &restore_request(&article.second),
        )
        .await;

    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(limited.error_code(), "rate_limited");
    assert!(limited.headers.contains_key(RETRY_AFTER));
    assert_eq!(app.revision_count().await, 2);
}

#[sqlx::test(migrations = "../migrations")]
async fn lets_exactly_one_of_two_concurrent_restores_win(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let article = article_with_two_revisions(&app, &jane, "rhemon").await;
    let body = restore_request(&article.second);

    let (by_jane, by_john) = tokio::join!(
        app.restore(&jane, &article.id, &article.first, &body),
        app.restore(&john, &article.id, &article.first, &body),
    );

    let mut statuses = [by_jane.status, by_john.status];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::CREATED, StatusCode::CONFLICT]);
    let loser = if by_jane.status == StatusCode::CONFLICT {
        &by_jane
    } else {
        &by_john
    };
    assert_eq!(loser.error_code(), "revision_conflict");
    assert_eq!(app.revision_count().await, 3);
}

#[sqlx::test(migrations = "../migrations")]
async fn serializes_concurrent_restores_of_one_account(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let first = article_with_two_revisions(&app, &jane, "rhemon").await;
    let second = article_with_two_revisions(&app, &jane, "other").await;

    let first_request = restore_request(&first.second);
    let second_request = restore_request(&second.second);
    let (on_first, on_second) = tokio::join!(
        app.restore(&jane, &first.id, &first.first, &first_request),
        app.restore(&jane, &second.id, &second.first, &second_request),
    );

    assert_eq!(on_first.status, StatusCode::CREATED, "{}", on_first.body);
    assert_eq!(on_second.status, StatusCode::CREATED, "{}", on_second.body);
    assert_eq!(app.revision_count().await, 6);
}

#[sqlx::test(migrations = "../migrations")]
async fn enforces_the_restore_limit_between_concurrent_requests(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let first = article_with_two_revisions(&app, &jane, "rhemon").await;
    let second = article_with_two_revisions(&app, &jane, "other").await;
    app.insert_restorations(&first, RESTORES_PER_ACCOUNT - 1, "1 hour")
        .await;
    let mut blocker = app.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM articles FOR UPDATE")
        .execute(&mut *blocker)
        .await
        .unwrap();

    let first_request = restore_request(&first.second);
    let second_request = restore_request(&second.second);
    let release = async {
        app.wait_for_blocked_requests(2).await;
        blocker.rollback().await.unwrap();
    };
    let (on_first, on_second, ()) = tokio::join!(
        app.restore(&jane, &first.id, &first.first, &first_request),
        app.restore(&jane, &second.id, &second.first, &second_request),
        release,
    );

    let (winner, loser) = if on_first.status == StatusCode::CREATED {
        (on_first, on_second)
    } else {
        (on_second, on_first)
    };
    assert_eq!(winner.status, StatusCode::CREATED, "{}", winner.body);
    assert_eq!(
        loser.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{}",
        loser.body
    );
    assert_eq!(loser.error_code(), "restore_limit_reached");
}

#[sqlx::test(migrations = "../migrations")]
async fn references_the_media_of_the_restored_revision(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let media = [
        app.insert_media(jane.user_id).await,
        app.insert_media(jane.user_id).await,
    ];
    let created = app.create_article(&jane, "rhemon").await;
    let id = created.body["id"].as_str().unwrap();
    let with_media = app
        .publish(
            &jane,
            id,
            &created.body["revision"]["id"],
            with_figures(document("Rhemon", "Pictures."), &media),
        )
        .await;
    let without_media = app
        .publish(
            &jane,
            id,
            &with_media.body["revision"]["id"],
            document("Rhemon", "No pictures."),
        )
        .await;

    let restored = app
        .restore(
            &john,
            id,
            &with_media.body["revision"]["id"],
            &restore_request(&without_media.body["revision"]["id"]),
        )
        .await;

    assert_eq!(restored.status, StatusCode::CREATED, "{}", restored.body);
    let mut expected = media.to_vec();
    expected.sort_unstable();
    assert_eq!(
        app.revision_media(&restored.body["revision"]["id"]).await,
        expected
    );
    assert_eq!(restored.body["document"], with_media.body["document"]);
}

#[sqlx::test(migrations = "../migrations")]
async fn refuses_to_restore_removed_media(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let media = [
        app.insert_media(jane.user_id).await,
        app.insert_media(jane.user_id).await,
    ];
    let created = app.create_article(&jane, "rhemon").await;
    let id = created.body["id"].as_str().unwrap();
    let with_media = app
        .publish(
            &jane,
            id,
            &created.body["revision"]["id"],
            with_figures(document("Rhemon", "Pictures."), &media),
        )
        .await;
    let without_media = app
        .publish(
            &jane,
            id,
            &with_media.body["revision"]["id"],
            document("Rhemon", "No pictures."),
        )
        .await;
    let head = without_media.body["revision"]["id"].clone();
    let revisions_before = app.stored_revisions().await;
    app.remove_media(media[0]).await;
    app.remove_media(media[1]).await;

    let response = app
        .restore(
            &jane,
            id,
            &with_media.body["revision"]["id"],
            &restore_request(&head),
        )
        .await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(response.error_code(), "media_removed");
    let mut expected: Vec<String> = media.iter().map(Uuid::to_string).collect();
    expected.sort();
    assert_eq!(
        response.body["error"]["details"]["media_ids"],
        json!(expected)
    );
    assert_eq!(app.stored_revisions().await, revisions_before);
    let current = app.get(&format!("/api/v1/articles/{id}")).await;
    assert_eq!(current.body["revision"]["id"], head);
}

#[sqlx::test(migrations = "../migrations")]
async fn names_only_the_removed_media(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let media = [
        app.insert_media(jane.user_id).await,
        app.insert_media(jane.user_id).await,
    ];
    let created = app.create_article(&jane, "rhemon").await;
    let id = created.body["id"].as_str().unwrap();
    let with_media = app
        .publish(
            &jane,
            id,
            &created.body["revision"]["id"],
            with_figures(document("Rhemon", "Pictures."), &media),
        )
        .await;
    let head = app
        .publish(
            &jane,
            id,
            &with_media.body["revision"]["id"],
            document("Rhemon", "No pictures."),
        )
        .await
        .body["revision"]["id"]
        .clone();
    app.remove_media(media[1]).await;

    let response = app
        .restore(
            &jane,
            id,
            &with_media.body["revision"]["id"],
            &restore_request(&head),
        )
        .await;

    assert_eq!(response.error_code(), "media_removed");
    assert_eq!(
        response.body["error"]["details"]["media_ids"],
        json!([media[1].to_string()])
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn refuses_a_removed_background_before_reading_the_document(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let media = app.insert_media(jane.user_id).await;
    let created = app.create_article(&jane, "rhemon").await;
    let id = created.body["id"].as_str().unwrap();
    let mut with_background = document("Rhemon", "Background.");
    with_background["nodes"][ROOT]["style"] =
        json!({ "background": { "image": { "media": media, "fit": "cover" } } });
    let published = app
        .publish(&jane, id, &created.body["revision"]["id"], with_background)
        .await;
    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
    let revision = &published.body["revision"]["id"];
    let head = app
        .publish(&jane, id, revision, document("Rhemon", "No background."))
        .await
        .body["revision"]["id"]
        .clone();
    app.remove_media(media).await;
    let revision_id = |value: &Value| Uuid::parse_str(value.as_str().unwrap()).unwrap().into();

    let refused = check_restore_preconditions(
        &app.pool,
        &ArticleLookup::parse(id).unwrap(),
        revision_id(revision),
        revision_id(&head),
        jane.user_id,
    )
    .await;
    assert!(matches!(
        refused,
        Err(RestoreRevisionError::MediaRemoved(removed)) if removed.len() == 1
    ));

    let response = app
        .restore(&jane, id, revision, &restore_request(&head))
        .await;
    assert_eq!(response.error_code(), "media_removed");
    assert_eq!(
        response.body["error"]["details"]["media_ids"],
        json!([media.to_string()])
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn leaves_existing_revisions_unchanged(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = article_with_two_revisions(&app, &jane, "rhemon").await;
    let before = app.stored_revisions().await;

    let restored = app
        .restore(
            &jane,
            &article.id,
            &article.first,
            &restore_request(&article.second),
        )
        .await;

    assert_eq!(restored.status, StatusCode::CREATED, "{}", restored.body);
    let after = app.stored_revisions().await;
    assert_eq!(after.len(), before.len() + 1);
    assert!(before.iter().all(|row| after.contains(row)));
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_restorations_across_articles_in_the_database(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let article = article_with_two_revisions(&app, &jane, "rhemon").await;
    let other = article_with_two_revisions(&app, &jane, "other").await;

    let error = sqlx::query(
        "INSERT INTO article_revisions
             (id, article_id, parent_revision_id, author_identity_id, summary, schema_version,
              document, restored_from_revision_id)
         VALUES ($1, $2, $3, $4, '', 1, '{}'::jsonb, $5)",
    )
    .bind(Uuid::now_v7())
    .bind(Uuid::parse_str(&other.id).unwrap())
    .bind(Uuid::parse_str(other.second.as_str().unwrap()).unwrap())
    .bind(jane.user_id.as_uuid())
    .bind(Uuid::parse_str(article.first.as_str().unwrap()).unwrap())
    .execute(&app.pool)
    .await
    .unwrap_err();

    assert_eq!(
        error.as_database_error().unwrap().constraint(),
        Some("article_revisions_restored_from_fkey")
    );
}
