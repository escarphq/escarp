// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{net::SocketAddr, num::NonZeroUsize, time::Duration};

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
    licences::{CURRENT_LICENCE_KEY, CURRENT_TERMS_VERSION},
    state::AppState,
};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool};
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
const FIGURE: &str = "00000000-0000-7000-8000-000000000005";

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

fn with_figure(mut document: Value, media: Uuid) -> Value {
    document["nodes"][FIGURE] = json!({ "type": "figure", "media": media, "alt": "An image" });
    document["nodes"][ROOT]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(FIGURE));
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

fn current_licence() -> Value {
    json!({ "key": CURRENT_LICENCE_KEY, "terms_version": CURRENT_TERMS_VERSION })
}

fn old_licence() -> Value {
    json!({ "key": CURRENT_LICENCE_KEY, "terms_version": "0" })
}

fn with_licence(mut body: Value, licence: Option<Value>) -> Value {
    if let Some(licence) = licence {
        body["licence"] = licence;
    }
    body
}

impl ApiResponse {
    fn expect(self, status: StatusCode) -> Self {
        assert_eq!(self.status, status, "{}", self.body);
        self
    }

    fn expect_error(self, status: StatusCode, code: &str) -> Self {
        assert_eq!(self.status, status, "{}", self.body);
        assert_eq!(self.error_code(), code, "{}", self.body);
        self
    }

    fn expect_consent_required(self, reason: &str) -> Self {
        let response = self.expect_error(StatusCode::CONFLICT, "licence_consent_required");
        assert_eq!(
            response.body["error"]["details"],
            json!({ "licence": current_licence(), "reason": reason })
        );
        response
    }
}

fn required(reason: &str) -> Value {
    json!({ "required": true, "licence": current_licence(), "reason": reason })
}

fn satisfied() -> Value {
    json!({ "required": false, "licence": current_licence(), "reason": null })
}

impl TestApp {
    async fn get_as(&self, path: &str, session: &Session) -> ApiResponse {
        self.send_raw(Method::GET, path, Some(session), None, None)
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

    async fn create_article_with(
        &self,
        session: &Session,
        slug: &str,
        document: Value,
        licence: Option<Value>,
    ) -> ApiResponse {
        let body = json!({
            "slug": slug,
            "language": "en",
            "summary": "Create article",
            "document": document
        });
        self.post("/api/v1/articles", session, &with_licence(body, licence))
            .await
    }

    async fn create_article(&self, session: &Session, slug: &str) -> ApiResponse {
        self.create_article_with(
            session,
            slug,
            document("Rhemon", "First version."),
            Some(current_licence()),
        )
        .await
        .expect(StatusCode::CREATED)
    }

    async fn publish_raw(
        &self,
        session: &Session,
        article: &str,
        base: &Value,
        licence: Option<Value>,
    ) -> ApiResponse {
        let body = json!({
            "base_revision_id": base,
            "summary": "Edit",
            "document": document("Rhemon", "Another version.")
        });
        self.post(
            &format!("/api/v1/articles/{article}/revisions"),
            session,
            &with_licence(body, licence),
        )
        .await
    }

    async fn restore_raw(
        &self,
        session: &Session,
        article: &str,
        revision: &Value,
        base: &Value,
        licence: Option<Value>,
    ) -> ApiResponse {
        let revision = revision.as_str().unwrap();
        self.post(
            &format!("/api/v1/articles/{article}/revisions/{revision}/restore"),
            session,
            &with_licence(json!({ "base_revision_id": base }), licence),
        )
        .await
    }

    async fn create_draft(&self, session: &Session, body: &Value) -> ApiResponse {
        self.post("/api/v1/drafts", session, body).await
    }

    async fn publish_draft_raw(
        &self,
        session: &Session,
        draft: &str,
        licence: Option<Value>,
    ) -> ApiResponse {
        self.post(
            &format!("/api/v1/drafts/{draft}/publish"),
            session,
            &with_licence(json!({ "version": 1, "summary": "Publish" }), licence),
        )
        .await
    }

    async fn consent_status(&self, session: &Session, article: &str) -> ApiResponse {
        self.get_as(
            &format!("/api/v1/articles/{article}/licence-consent"),
            session,
        )
        .await
        .expect(StatusCode::OK)
    }

    async fn article_consents(&self) -> Vec<(Uuid, Uuid, String, String, Uuid)> {
        sqlx::query_as(
            "SELECT account_id, article_id, licence_key, terms_version, revision_id
             FROM article_licence_consents
             ORDER BY id",
        )
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }

    async fn profile_consents(&self) -> Vec<(Uuid, String, String)> {
        sqlx::query_as(
            "SELECT account_id, licence_key, terms_version
             FROM profile_licence_consents
             ORDER BY id",
        )
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }

    async fn count(&self, table: &str) -> i64 {
        sqlx::query_scalar(AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn insert_media(&self, owner: IdentityId, released: bool) -> Uuid {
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
             VALUES ($1, $2, 'ready', 'image/png', 100, $3, 10, 10, 'CC0-1.0',
                     CASE WHEN $4 THEN now() END)",
        )
        .bind(id)
        .bind(owner.as_uuid())
        .bind(&sha256)
        .bind(released)
        .execute(&self.pool)
        .await
        .unwrap();
        id
    }

    async fn insert_unlicensed_article(&self, author: IdentityId) -> (Uuid, Uuid) {
        let article = Uuid::now_v7();
        let revision = Uuid::now_v7();
        let mut transaction = self.pool.begin().await.unwrap();
        sqlx::query(
            "INSERT INTO articles (id, slug, language, text_kind, title, head_revision_id)
             VALUES ($1, 'legacy', 'und', 'article', 'Legacy', $2)",
        )
        .bind(article)
        .bind(revision)
        .execute(&mut *transaction)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO article_addresses (language, slug, article_id) VALUES ('und', 'legacy', $1)",
        )
        .bind(article)
        .execute(&mut *transaction)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO article_revisions
                 (id, article_id, author_identity_id, summary, schema_version, document)
             VALUES ($1, $2, $3, '', 1, $4::jsonb)",
        )
        .bind(revision)
        .bind(article)
        .bind(author.as_uuid())
        .bind(document("Legacy", "Old text.").to_string())
        .execute(&mut *transaction)
        .await
        .unwrap();
        transaction.commit().await.unwrap();
        (article, revision)
    }

    async fn insert_old_consent(&self, account: IdentityId, article: Uuid, revision: Uuid) {
        sqlx::query(
            "INSERT INTO article_licence_consents
                 (id, account_id, article_id, licence_key, terms_version, revision_id)
             VALUES (gen_random_uuid(), $1, $2, $3, '0', $4)",
        )
        .bind(account.as_uuid())
        .bind(article)
        .bind(CURRENT_LICENCE_KEY)
        .bind(revision)
        .execute(&self.pool)
        .await
        .unwrap();
    }
}

fn profile_document(title: &str) -> Value {
    let heading = "00000000-0000-7000-8000-000000000012";
    let root = "00000000-0000-7000-8000-000000000011";
    json!({
        "schema": 1,
        "root": root,
        "nodes": {
            root: { "type": "profile", "children": [heading] },
            heading: { "type": "heading", "content": [{ "type": "text", "text": title }] }
        }
    })
}

fn draft_id(response: &ApiResponse) -> String {
    response.body["draft"]["id"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_a_first_publication_without_a_licence(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;

    app.create_article_with(&jane, "rhemon", document("Rhemon", "Text."), None)
        .await
        .expect_consent_required("missing");

    assert_eq!(app.count("articles").await, 0);
    assert_eq!(app.count("article_revisions").await, 0);
    assert!(app.article_consents().await.is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn records_the_proof_with_the_first_publication(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;

    let created = app.create_article(&jane, "rhemon").await;

    assert_eq!(created.body["revision"]["licence"], current_licence());
    let article: Uuid = created.body["id"].as_str().unwrap().parse().unwrap();
    let revision: Uuid = created.body["revision"]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(
        app.article_consents().await,
        vec![(
            jane.user_id.as_uuid(),
            article,
            CURRENT_LICENCE_KEY.to_owned(),
            CURRENT_TERMS_VERSION.to_owned(),
            revision
        )]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_later_revisions_without_repeating_the_licence(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let created = app.create_article(&jane, "rhemon").await;
    let id = created.body["id"].as_str().unwrap();

    let edited = app
        .publish_raw(&jane, id, &created.body["revision"]["id"], None)
        .await
        .expect(StatusCode::CREATED);

    assert_eq!(edited.body["revision"]["licence"], current_licence());
    assert_eq!(app.article_consents().await.len(), 1);
    let again = app
        .publish_raw(
            &jane,
            id,
            &edited.body["revision"]["id"],
            Some(current_licence()),
        )
        .await
        .expect(StatusCode::CREATED);
    assert_eq!(again.body["revision"]["licence"], current_licence());
    assert_eq!(app.article_consents().await.len(), 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn asks_every_co_author_for_a_personal_confirmation(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let created = app.create_article(&jane, "rhemon").await;
    let id = created.body["id"].as_str().unwrap();
    let base = &created.body["revision"]["id"];

    app.publish_raw(&john, id, base, None)
        .await
        .expect_consent_required("missing");
    assert_eq!(app.count("article_revisions").await, 1);
    let published = app
        .publish_raw(&john, id, base, Some(current_licence()))
        .await
        .expect(StatusCode::CREATED);

    assert_eq!(published.body["revision"]["author"]["username"], "john");
    let accounts: Vec<Uuid> = app
        .article_consents()
        .await
        .into_iter()
        .map(|consent| consent.0)
        .collect();
    assert_eq!(
        accounts,
        vec![jane.user_id.as_uuid(), john.user_id.as_uuid()]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_a_licence_other_than_the_current_one(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;

    app.create_article_with(
        &jane,
        "rhemon",
        document("Rhemon", "Text."),
        Some(old_licence()),
    )
    .await
    .expect_consent_required("terms_changed");
    assert_eq!(app.count("articles").await, 0);

    let created = app.create_article(&jane, "rhemon").await;
    app.publish_raw(
        &jane,
        created.body["id"].as_str().unwrap(),
        &created.body["revision"]["id"],
        Some(old_licence()),
    )
    .await
    .expect_consent_required("terms_changed");
    app.publish_raw(
        &jane,
        created.body["id"].as_str().unwrap(),
        &created.body["revision"]["id"],
        Some(json!({ "key": "CC0-1.0", "terms_version": CURRENT_TERMS_VERSION })),
    )
    .await
    .expect_consent_required("terms_changed");
    assert_eq!(app.count("article_revisions").await, 1);
    assert_eq!(app.article_consents().await.len(), 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_a_malformed_licence(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;

    for licence in [
        json!("CC-BY-SA-4.0"),
        json!({ "key": CURRENT_LICENCE_KEY }),
        json!({ "key": CURRENT_LICENCE_KEY, "terms_version": "1", "extra": true }),
    ] {
        app.create_article_with(&jane, "rhemon", document("Rhemon", "Text."), Some(licence))
            .await
            .expect_error(StatusCode::BAD_REQUEST, "invalid_request_body");
    }
    assert_eq!(app.count("articles").await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn asks_again_when_the_terms_changed(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let created = app.create_article(&jane, "rhemon").await;
    let id = created.body["id"].as_str().unwrap();
    let base = &created.body["revision"]["id"];
    let article: Uuid = id.parse().unwrap();
    let revision: Uuid = base.as_str().unwrap().parse().unwrap();
    app.insert_old_consent(john.user_id, article, revision)
        .await;

    assert_eq!(
        app.consent_status(&john, id).await.body,
        required("terms_changed")
    );
    app.publish_raw(&john, id, base, None)
        .await
        .expect_consent_required("terms_changed");
    app.publish_raw(&john, id, base, Some(current_licence()))
        .await
        .expect(StatusCode::CREATED);

    assert_eq!(app.consent_status(&john, id).await.body, satisfied());
    assert_eq!(app.article_consents().await.len(), 3);
}

#[sqlx::test(migrations = "../migrations")]
async fn reports_the_consent_status_of_the_signed_in_account(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let created = app.create_article(&jane, "rhemon").await;
    let id = created.body["id"].as_str().unwrap();

    let own = app.consent_status(&jane, id).await;
    assert_eq!(own.body, satisfied());
    assert_eq!(own.headers[CACHE_CONTROL], "no-store");
    assert_eq!(
        app.consent_status(&john, id).await.body,
        required("missing")
    );
    assert_eq!(
        app.consent_status(&john, "en:rhemon").await.body,
        required("missing")
    );
    app.get("/api/v1/articles/en:rhemon/licence-consent")
        .await
        .expect_error(StatusCode::UNAUTHORIZED, "unauthenticated");
    app.get_as("/api/v1/articles/en:unknown/licence-consent", &john)
        .await
        .expect_error(StatusCode::NOT_FOUND, "not_found");
    app.get_as(
        &format!("/api/v1/articles/{}/licence-consent", Uuid::now_v7()),
        &john,
    )
    .await
    .expect_error(StatusCode::NOT_FOUND, "not_found");
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_article_responses_free_of_account_data(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let created = app.create_article(&jane, "rhemon").await;
    let id = created.body["id"].as_str().unwrap();
    let head = created.body["revision"]["id"].as_str().unwrap();

    let article = app.get(&format!("/api/v1/articles/{id}")).await;
    let revision = app
        .get(&format!("/api/v1/articles/{id}/revisions/{head}"))
        .await;
    let listed = app.get(&format!("/api/v1/articles/{id}/revisions")).await;

    assert_eq!(article.body, revision.body);
    assert_eq!(article.body, created.body);
    assert_eq!(article.body["revision"]["licence"], current_licence());
    assert!(article.body.get("licence_consent").is_none());
    assert_eq!(listed.body["revisions"][0]["licence"], current_licence());
}

#[sqlx::test(migrations = "../migrations")]
async fn shows_no_licence_for_revisions_without_a_proof(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let (article, revision) = app.insert_unlicensed_article(jane.user_id).await;

    let read = app
        .get(&format!("/api/v1/articles/{article}"))
        .await
        .expect(StatusCode::OK);

    assert_eq!(read.body["revision"]["id"], revision.to_string());
    assert_eq!(read.body["revision"]["licence"], Value::Null);
    let id = article.to_string();
    assert_eq!(
        app.consent_status(&jane, &id).await.body,
        required("missing")
    );
    let edited = app
        .publish_raw(
            &jane,
            &id,
            &read.body["revision"]["id"],
            Some(current_licence()),
        )
        .await
        .expect(StatusCode::CREATED);
    assert_eq!(edited.body["revision"]["licence"], current_licence());
    let listed = app.get(&format!("/api/v1/articles/{id}/revisions")).await;
    assert_eq!(listed.body["revisions"][1]["licence"], Value::Null);
}

#[sqlx::test(migrations = "../migrations")]
async fn asks_for_a_confirmation_before_restoring_a_revision(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let created = app.create_article(&jane, "rhemon").await;
    let id = created.body["id"].as_str().unwrap();
    let first = &created.body["revision"]["id"];
    let second = app
        .publish_raw(&jane, id, first, None)
        .await
        .expect(StatusCode::CREATED);
    let head = &second.body["revision"]["id"];

    app.restore_raw(&john, id, first, head, None)
        .await
        .expect_consent_required("missing");
    assert_eq!(app.count("article_revisions").await, 2);
    let restored = app
        .restore_raw(&john, id, first, head, Some(current_licence()))
        .await
        .expect(StatusCode::CREATED);

    assert_eq!(restored.body["revision"]["licence"], current_licence());
    assert_eq!(app.consent_status(&john, id).await.body, satisfied());
    let restored_again = app
        .restore_raw(&jane, id, head, &restored.body["revision"]["id"], None)
        .await
        .expect(StatusCode::CREATED);
    assert_eq!(
        restored_again.body["revision"]["licence"],
        current_licence()
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn asks_for_a_confirmation_before_publishing_a_translation(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let created = app.create_article(&jane, "rhemon").await;
    let source = created.body["revision"]["id"].clone();
    let draft = app
        .create_draft(
            &jane,
            &json!({
                "kind": "article",
                "slug": "rhemon-de",
                "language": "de",
                "translation_source_revision_id": source,
                "document": document("Rhemon", "Text.")
            }),
        )
        .await
        .expect(StatusCode::CREATED);
    assert_eq!(draft.body["licence_consent"], required("missing"));
    let draft = draft_id(&draft);

    app.publish_draft_raw(&jane, &draft, None)
        .await
        .expect_consent_required("missing");
    assert_eq!(app.article_consents().await.len(), 1);
    let published = app
        .publish_draft_raw(&jane, &draft, Some(current_licence()))
        .await
        .expect(StatusCode::CREATED);

    assert_eq!(published.body["revision"]["licence"], current_licence());
    assert_eq!(app.article_consents().await.len(), 2);
    assert_eq!(
        app.consent_status(&jane, "de:rhemon-de").await.body,
        satisfied()
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn reports_the_consent_status_in_draft_responses(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let created = app.create_article(&jane, "rhemon").await;
    let id = created.body["id"].as_str().unwrap();
    let body = json!({
        "kind": "article",
        "article_id": id,
        "base_revision_id": created.body["revision"]["id"],
        "document": document("Rhemon", "Draft.")
    });

    let janes = app
        .create_draft(&jane, &body)
        .await
        .expect(StatusCode::CREATED);
    let johns = app
        .create_draft(&john, &body)
        .await
        .expect(StatusCode::CREATED);
    let new = app
        .create_draft(
            &john,
            &json!({ "kind": "article", "slug": "other", "language": "en", "document": document("Other", "Text.") }),
        )
        .await
        .expect(StatusCode::CREATED);

    assert_eq!(janes.body["licence_consent"], satisfied());
    assert_eq!(johns.body["licence_consent"], required("missing"));
    assert_eq!(new.body["licence_consent"], required("missing"));
    let read = app
        .get_as(&format!("/api/v1/drafts/{}", draft_id(&johns)), &john)
        .await
        .expect(StatusCode::OK);
    assert_eq!(read.body["licence_consent"], required("missing"));
    let saved = app
        .put(
            &format!("/api/v1/drafts/{}", draft_id(&johns)),
            &john,
            &json!({ "version": 1, "document": document("Rhemon", "Edited draft.") }),
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(saved.body["licence_consent"], required("missing"));
    assert!(app.article_consents().await.len() == 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_drafts_with_a_licence_and_replays_them_without_one(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let draft = app
        .create_draft(
            &jane,
            &json!({ "kind": "article", "slug": "rhemon", "language": "en", "document": document("Rhemon", "Text.") }),
        )
        .await
        .expect(StatusCode::CREATED);
    let draft = draft_id(&draft);

    app.publish_draft_raw(&jane, &draft, None)
        .await
        .expect_consent_required("missing");
    assert_eq!(app.count("article_drafts").await, 1);
    let published = app
        .publish_draft_raw(&jane, &draft, Some(current_licence()))
        .await
        .expect(StatusCode::CREATED);
    let replayed = app
        .publish_draft_raw(&jane, &draft, None)
        .await
        .expect(StatusCode::CREATED);

    assert_eq!(replayed.body, published.body);
    assert_eq!(published.body["revision"]["licence"], current_licence());
    assert_eq!(app.article_consents().await.len(), 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_profile_consent_apart_from_article_consent(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    app.create_article(&jane, "rhemon").await;
    let own = "/api/v1/account/profile/document";

    let before = app.get_as(own, &jane).await.expect(StatusCode::OK);
    assert_eq!(before.body["licence_consent"], required("missing"));
    let draft = app
        .create_draft(
            &jane,
            &json!({ "kind": "profile", "document": profile_document("Jane") }),
        )
        .await
        .expect(StatusCode::CREATED);
    assert_eq!(draft.body["licence_consent"], required("missing"));
    let draft = draft_id(&draft);

    let without = app
        .post(
            &format!("/api/v1/drafts/{draft}/publish"),
            &jane,
            &json!({ "version": 1 }),
        )
        .await;
    without.expect_consent_required("missing");
    assert!(app.profile_consents().await.is_empty());
    assert_eq!(app.count("profile_documents").await, 0);
    let published = app
        .post(
            &format!("/api/v1/drafts/{draft}/publish"),
            &jane,
            &json!({ "version": 1, "licence": current_licence() }),
        )
        .await
        .expect(StatusCode::OK);

    assert_eq!(
        published.body["profile_document"]["licence"],
        current_licence()
    );
    assert_eq!(published.body["licence_consent"], satisfied());
    let after = app.get_as(own, &jane).await.expect(StatusCode::OK);
    assert_eq!(after.body["licence_consent"], satisfied());
    assert_eq!(after.body["profile_document"]["licence"], current_licence());
    let public = app
        .get("/api/v1/users/jane/document")
        .await
        .expect(StatusCode::OK);
    assert_eq!(
        public.body["profile_document"]["licence"],
        current_licence()
    );
    assert!(public.body.get("licence_consent").is_none());
    assert_eq!(
        app.profile_consents().await,
        vec![(
            jane.user_id.as_uuid(),
            CURRENT_LICENCE_KEY.to_owned(),
            CURRENT_TERMS_VERSION.to_owned()
        )]
    );
    assert_eq!(app.article_consents().await.len(), 1);
    let john = app.sign_in("john").await;
    assert_eq!(
        app.consent_status(&john, "en:rhemon").await.body,
        required("missing")
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn asks_again_for_the_profile_when_the_terms_changed(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    sqlx::query(
        "INSERT INTO profile_licence_consents (id, account_id, licence_key, terms_version)
         VALUES (gen_random_uuid(), $1, $2, '0')",
    )
    .bind(jane.user_id.as_uuid())
    .bind(CURRENT_LICENCE_KEY)
    .execute(&app.pool)
    .await
    .unwrap();

    let status = app
        .get_as("/api/v1/account/profile/document", &jane)
        .await
        .expect(StatusCode::OK);

    assert_eq!(status.body["licence_consent"], required("terms_changed"));
}

#[sqlx::test(migrations = "../migrations")]
async fn leaves_no_proof_behind_when_the_publication_fails_after_the_check(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let unreleased = app.insert_media(jane.user_id, false).await;

    app.create_article_with(
        &jane,
        "rhemon",
        with_figure(document("Rhemon", "Text."), unreleased),
        Some(current_licence()),
    )
    .await
    .expect_error(StatusCode::CONFLICT, "media_not_released");

    assert!(app.article_consents().await.is_empty());
    assert_eq!(app.count("articles").await, 0);
    let released = app.insert_media(jane.user_id, true).await;
    app.create_article_with(
        &jane,
        "rhemon",
        with_figure(document("Rhemon", "Text."), released),
        Some(current_licence()),
    )
    .await
    .expect(StatusCode::CREATED);
    assert_eq!(app.article_consents().await.len(), 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn leaves_no_proof_behind_when_the_base_revision_is_stale(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let created = app.create_article(&jane, "rhemon").await;
    let id = created.body["id"].as_str().unwrap();
    let first = &created.body["revision"]["id"];
    app.publish_raw(&jane, id, first, None)
        .await
        .expect(StatusCode::CREATED);

    app.publish_raw(&john, id, first, Some(current_licence()))
        .await
        .expect_error(StatusCode::CONFLICT, "revision_conflict");

    assert_eq!(app.article_consents().await.len(), 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_proofs_immutable(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    app.create_article(&jane, "rhemon").await;
    app.post(
        &format!(
            "/api/v1/drafts/{}/publish",
            draft_id(
                &app.create_draft(
                    &jane,
                    &json!({ "kind": "profile", "document": profile_document("Jane") })
                )
                .await
                .expect(StatusCode::CREATED)
            )
        ),
        &jane,
        &json!({ "version": 1, "licence": current_licence() }),
    )
    .await
    .expect(StatusCode::OK);

    for table in ["article_licence_consents", "profile_licence_consents"] {
        for statement in [
            format!("UPDATE {table} SET terms_version = '9'"),
            format!("DELETE FROM {table}"),
            format!("TRUNCATE {table}"),
        ] {
            let error = sqlx::query(AssertSqlSafe(statement.clone()))
                .execute(&app.pool)
                .await
                .unwrap_err();
            assert!(
                error.to_string().contains("licence consents are immutable"),
                "{statement}: {error}"
            );
        }
        assert_eq!(app.count(table).await, 1);
    }
}
