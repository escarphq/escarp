// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

#[path = "common/undetermined_articles.rs"]
mod undetermined_articles;

use std::{io::Cursor, net::SocketAddr, num::NonZeroUsize, sync::Arc, time::Duration};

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
        ArticleConfig, DraftConfig, EmailVerificationConfig, MediaConfig, RegistrationConfig,
        SessionConfig,
    },
    media::{MediaState, MediaStorage, process_next_media},
    permissions::grant_administrator,
    redactions::RedactionRegister,
    state::AppState,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tempfile::TempDir;
use tower::ServiceExt;
use undetermined_articles::insert_undetermined_article;
use uuid::Uuid;

const CLIENT: &str = "198.51.100.7";
const PASSWORD: &str = "correct horse battery staple";
const UNLIMITED_REQUESTS: u32 = 1_000;
const CSRF_HEADER: &str = "x-csrf-token";
const VALIDITY: Duration = Duration::from_secs(3600);
const LINK_CHANGES_PER_DAY: i64 = 30;

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";
const INTRO: &str = "00000000-0000-7000-8000-000000000003";
const PARAGRAPH: &str = "00000000-0000-7000-8000-000000000004";
const FIGURE: &str = "00000000-0000-7000-8000-000000000005";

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

fn document_with_figure(title: &str, media: &str) -> Value {
    let mut document = document(title);
    document["nodes"][ROOT]["children"] = json!([HEADING, INTRO, FIGURE]);
    document["nodes"][FIGURE] = json!({ "type": "figure", "media": media, "alt": "A test image" });
    document
}

fn png() -> Vec<u8> {
    let image = image::RgbImage::from_fn(16, 16, |x, y| {
        image::Rgb([u8::try_from(x).unwrap(), u8::try_from(y).unwrap(), 128])
    });
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    bytes.into_inner()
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

    fn languages(&self) -> Vec<&str> {
        self.body["translations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|translation| translation["language"].as_str().unwrap())
            .collect()
    }

    fn changes(&self) -> &Vec<Value> {
        self.body["changes"].as_array().unwrap()
    }
}

fn kinds(changes: &[Value]) -> Vec<&str> {
    changes
        .iter()
        .map(|change| change["kind"].as_str().unwrap())
        .collect()
}

fn members(change: &Value) -> Vec<&str> {
    let mut members = vec![change["article"]["article_id"].as_str().unwrap()];
    if let Some(linked) = change["linked_article"]["article_id"].as_str() {
        members.push(linked);
    }
    members.sort_unstable();
    members
}

fn sorted(mut ids: Vec<&str>) -> Vec<&str> {
    ids.sort_unstable();
    ids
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
    media: Option<Arc<MediaState>>,
    _storage: Option<TempDir>,
    _register_directory: Option<TempDir>,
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
            media: None,
            _storage: None,
            _register_directory: None,
        }
    }

    fn with_media(pool: PgPool) -> Self {
        let storage = TempDir::new().unwrap();
        let media = Arc::new(MediaState::new(
            MediaStorage::local(storage.path()).unwrap(),
            &MediaConfig::default(),
        ));
        let register_directory = TempDir::new().unwrap();
        let register = RedactionRegister::local(
            register_directory.path(),
            std::time::Duration::from_secs(3600),
        )
        .unwrap();
        let state = Self::state(&pool)
            .with_media(Arc::clone(&media))
            .with_redaction_register(Arc::new(register));
        Self {
            router: build_router(state),
            pool,
            media: Some(media),
            _storage: Some(storage),
            _register_directory: Some(register_directory),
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

    async fn post_empty(&self, path: &str, session: &Session) -> ApiResponse {
        self.send_raw(
            Method::POST,
            path,
            Some(session),
            Some(&session.csrf_token),
            None,
        )
        .await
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

    async fn create_article(
        &self,
        session: &Session,
        language: &str,
        slug: &str,
        title: &str,
    ) -> ApiResponse {
        let body = json!({
            "slug": slug,
            "language": language,
            "summary": "Create article",
            "document": document(title)
        });
        let response = self
            .write(Method::POST, "/api/v1/articles", session, &body)
            .await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        response
    }

    async fn publish_revision(
        &self,
        session: &Session,
        article: &str,
        base: &str,
        title: &str,
    ) -> ApiResponse {
        let body = json!({
            "base_revision_id": base,
            "summary": "Update article",
            "document": document(title)
        });
        let response = self
            .write(
                Method::POST,
                &format!("/api/v1/articles/{article}/revisions"),
                session,
                &body,
            )
            .await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        response
    }

    async fn link(&self, session: &Session, article: &str, other: &str) -> ApiResponse {
        self.write(
            Method::PUT,
            &format!("/api/v1/articles/{article}/translation-group"),
            session,
            &json!({ "article_id": other }),
        )
        .await
    }

    async fn link_ok(&self, session: &Session, article: &str, other: &str) -> ApiResponse {
        let response = self.link(session, article, other).await;
        assert_eq!(response.status, StatusCode::OK, "{}", response.body);
        response
    }

    async fn unlink(&self, session: &Session, article: &str, group: &str) -> ApiResponse {
        self.send_raw(
            Method::DELETE,
            &format!("/api/v1/articles/{article}/translation-group?group_id={group}"),
            Some(session),
            Some(&session.csrf_token),
            None,
        )
        .await
    }

    async fn translations(&self, article: &str) -> ApiResponse {
        let response = self
            .read(&format!("/api/v1/articles/{article}/translations"), None)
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

    async fn translation_draft(
        &self,
        session: &Session,
        source_revision: &str,
        language: &str,
        slug: &str,
        document: &Value,
    ) -> ApiResponse {
        let body = json!({
            "kind": "article",
            "translation_source_revision_id": source_revision,
            "language": language,
            "slug": slug,
            "document": document
        });
        self.write(Method::POST, "/api/v1/drafts", session, &body)
            .await
    }

    async fn create_translation_draft(
        &self,
        session: &Session,
        source_revision: &str,
        language: &str,
        slug: &str,
        title: &str,
    ) -> String {
        let response = self
            .translation_draft(session, source_revision, language, slug, &document(title))
            .await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        response.body["draft"]["id"].as_str().unwrap().to_owned()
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

    async fn publish_translation(
        &self,
        session: &Session,
        source_revision: &str,
        language: &str,
        slug: &str,
        title: &str,
    ) -> ApiResponse {
        let draft = self
            .create_translation_draft(session, source_revision, language, slug, title)
            .await;
        let response = self.publish_draft(session, &draft, 1).await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        response
    }

    async fn draft_version(&self, session: &Session, draft: &str) -> i64 {
        let response = self
            .read(&format!("/api/v1/drafts/{draft}"), Some(session))
            .await;
        assert_eq!(response.status, StatusCode::OK, "{}", response.body);
        response.body["draft"]["version"].as_i64().unwrap()
    }

    async fn change_draft(
        &self,
        session: &Session,
        draft: &str,
        version: i64,
        change: Value,
        title: &str,
    ) -> ApiResponse {
        let mut body = json!({ "version": version, "document": document(title) });
        body.as_object_mut()
            .unwrap()
            .extend(change.as_object().unwrap().clone());
        self.write(
            Method::PUT,
            &format!("/api/v1/drafts/{draft}"),
            session,
            &body,
        )
        .await
    }

    async fn history_rows(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM article_translation_changes")
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn insert_changes(
        &self,
        actor: IdentityId,
        articles: [&str; 2],
        recent: &[&str],
        old: &[&str],
    ) {
        let [article, other] = articles.map(|id| Uuid::parse_str(id).unwrap());
        let group = Uuid::now_v7();
        for (action, age) in recent
            .iter()
            .map(|action| (action, "1 hour"))
            .chain(old.iter().map(|action| (action, "25 hours")))
        {
            let linked = (*action != "unlinked").then_some(other);
            sqlx::query(
                "INSERT INTO article_translation_changes
                     (id, group_id, action, article_id, linked_article_id, actor_id, created_at)
                 VALUES ($1, $2, $3, $4, $5, $6, now() - $7::interval)",
            )
            .bind(Uuid::now_v7())
            .bind(group)
            .bind(action)
            .bind(article)
            .bind(linked)
            .bind(actor)
            .bind(age)
            .execute(&self.pool)
            .await
            .unwrap();
        }
    }

    async fn upload_released_image(&self, session: &Session) -> String {
        let bytes = png();
        let request = Request::builder()
            .method(Method::POST)
            .uri("/api/v1/media")
            .header(COOKIE, &session.cookie)
            .header(CSRF_HEADER, &session.csrf_token)
            .header(CONTENT_TYPE, "image/png")
            .header("content-length", bytes.len().to_string())
            .body(Body::from(bytes))
            .unwrap();
        let uploaded = self.dispatch(request).await;
        assert_eq!(uploaded.status, StatusCode::ACCEPTED, "{}", uploaded.body);
        let media = uploaded.body["media"]["id"].as_str().unwrap().to_owned();

        let state = self.media.as_ref().unwrap();
        while process_next_media(&self.pool, state).await.unwrap() {}
        let licensed = self
            .write(
                Method::PATCH,
                &format!("/api/v1/media/{media}"),
                session,
                &json!({ "license": "CC0-1.0" }),
            )
            .await;
        assert_eq!(licensed.status, StatusCode::OK, "{}", licensed.body);
        let released = self
            .post_empty(&format!("/api/v1/media/{media}/release"), session)
            .await;
        assert_eq!(released.status, StatusCode::OK, "{}", released.body);
        media
    }
}

fn unknown_uuid() -> String {
    Uuid::now_v7().to_string()
}

#[sqlx::test(migrations = "../migrations")]
async fn links_and_unlinks_translations_with_history(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let alpha = app.create_article(&jane, "en", "alpha", "Alpha").await;
    let beta = app.create_article(&jane, "de", "beta", "Beta").await;
    let (alpha_id, beta_id) = (alpha.id(), beta.id());

    let alone = app.translations("en:alpha").await;
    assert_eq!(alone.body["group_id"], Value::Null);
    assert_eq!(alone.languages(), ["en"]);
    assert_eq!(alone.body["translations"][0]["article_id"], alpha_id);

    let linked = app.link_ok(&jane, "en:alpha", beta_id).await;
    assert_eq!(linked.headers[CACHE_CONTROL], "no-store");
    let group = linked.body["group_id"].as_str().unwrap().to_owned();
    assert_eq!(
        linked.body["translations"],
        json!([
            { "article_id": beta_id, "language": "de", "slug": "beta", "title": "Beta" },
            { "article_id": alpha_id, "language": "en", "slug": "alpha", "title": "Alpha" }
        ])
    );
    for article in ["en:alpha", "de:beta"] {
        let listed = app.translations(article).await;
        assert_eq!(listed.body, linked.body, "{article}");
    }

    let repeated = app.link_ok(&jane, "de:beta", alpha_id).await;
    assert_eq!(repeated.body, linked.body);
    assert_eq!(app.history_rows().await, 1);

    let unlinked = app.unlink(&jane, "de:beta", &group).await;
    assert_eq!(unlinked.status, StatusCode::NO_CONTENT);
    let repeated = app.unlink(&jane, "de:beta", &group).await;
    assert_eq!(repeated.status, StatusCode::NO_CONTENT);
    assert_eq!(app.history_rows().await, 2);
    for article in ["en:alpha", "de:beta"] {
        let listed = app.translations(article).await;
        assert_eq!(listed.body["group_id"], Value::Null, "{article}");
        assert_eq!(listed.body["translations"].as_array().unwrap().len(), 1);
    }

    let history = app.history("en:alpha", "").await;
    let changes = history.changes();
    assert_eq!(kinds(changes), ["unlinked", "linked"]);
    assert_eq!(changes[0]["article"]["article_id"], beta_id);
    assert_eq!(changes[0]["linked_article"], Value::Null);
    assert_eq!(members(&changes[1]), sorted(vec![alpha_id, beta_id]));
    for change in changes {
        assert_eq!(change["changed_by"]["username"], "jane");
        assert_eq!(change["changed_by"]["kind"], "user");
        assert!(change["created_at"].is_string());
    }

    app.link_ok(&jane, "en:alpha", beta_id).await;
    assert_eq!(app.history_rows().await, 3);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_links_without_history(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let alpha = app.create_article(&jane, "en", "alpha", "Alpha").await;
    let beta = app.create_article(&jane, "de", "beta", "Beta").await;
    let other_english = app.create_article(&jane, "en", "gamma", "Gamma").await;
    let french = app.create_article(&jane, "fr", "delta", "Delta").await;
    let spanish = app.create_article(&jane, "es", "epsilon", "Epsilon").await;
    let undetermined = Uuid::now_v7();
    insert_undetermined_article(
        &app.pool,
        undetermined,
        jane.user_id,
        "zeta",
        "Zeta",
        &document("Zeta"),
    )
    .await;
    let undetermined = undetermined.to_string();

    let first = app.link_ok(&jane, "en:alpha", beta.id()).await;
    let first_group = first.body["group_id"].as_str().unwrap().to_owned();
    let second = app.link_ok(&jane, "fr:delta", spanish.id()).await;
    let second_group = second.body["group_id"].as_str().unwrap().to_owned();
    let rows = app.history_rows().await;
    assert_eq!(rows, 2);

    let unknown = unknown_uuid();
    let missing_article = app.link(&jane, &unknown, alpha.id()).await;
    assert_eq!(missing_article.status, StatusCode::NOT_FOUND);

    let same = app.link(&jane, "en:alpha", alpha.id()).await;
    assert_eq!(same.status, StatusCode::BAD_REQUEST);
    assert_eq!(same.error_code(), "same_article");

    let missing_other = app.link(&jane, "en:alpha", &unknown).await;
    assert_eq!(missing_other.status, StatusCode::BAD_REQUEST);
    assert_eq!(missing_other.error_code(), "unknown_article");

    for (article, other) in [("en:alpha", undetermined.as_str()), ("zeta", alpha.id())] {
        let required = app.link(&jane, article, other).await;
        assert_eq!(required.status, StatusCode::BAD_REQUEST, "{article}");
        assert_eq!(required.error_code(), "language_required");
        assert_eq!(required.detail("article_id"), undetermined);
    }

    let exists = app.link(&jane, "en:alpha", other_english.id()).await;
    assert_eq!(exists.status, StatusCode::CONFLICT);
    assert_eq!(exists.error_code(), "translation_exists");
    assert_eq!(exists.detail("article_id"), alpha.id());

    let differ = app.link(&jane, "en:alpha", french.id()).await;
    assert_eq!(differ.status, StatusCode::CONFLICT);
    assert_eq!(differ.error_code(), "translation_groups_differ");

    let foreign_group = app.unlink(&jane, "en:alpha", &second_group).await;
    assert_eq!(foreign_group.status, StatusCode::CONFLICT);
    assert_eq!(foreign_group.error_code(), "translation_group_conflict");

    let without_group = app
        .send_raw(
            Method::DELETE,
            "/api/v1/articles/en:alpha/translation-group",
            Some(&jane),
            Some(&jane.csrf_token),
            None,
        )
        .await;
    assert_eq!(without_group.status, StatusCode::BAD_REQUEST);
    assert_eq!(without_group.error_code(), "invalid_query");

    let alone = app.unlink(&jane, "en:gamma", &first_group).await;
    assert_eq!(alone.status, StatusCode::NO_CONTENT);

    assert_eq!(app.history_rows().await, rows);
    assert_eq!(app.translations("en:alpha").await.languages(), ["de", "en"]);
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_a_verified_session_and_csrf_token(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let alpha = app.create_article(&jane, "en", "alpha", "Alpha").await;
    let beta = app.create_article(&jane, "de", "beta", "Beta").await;
    let linked = app.link_ok(&jane, "en:alpha", beta.id()).await;
    let group = linked.body["group_id"].as_str().unwrap().to_owned();
    let rows = app.history_rows().await;

    let pending = app.register_account("pending").await;
    let refused = app.login("pending").await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(refused.error_code(), "email_not_verified");
    assert!(!refused.headers.contains_key(SET_COOKIE));
    let unverified: i64 = sqlx::query_scalar("SELECT count(*) FROM sessions WHERE user_id = $1")
        .bind(pending)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(unverified, 0);

    let link_path = format!("/api/v1/articles/{}/translation-group", alpha.id());
    let unlink_path = format!("{link_path}?group_id={group}");
    let body = json!({ "article_id": beta.id() }).to_string();
    let requests = [
        (Method::PUT, link_path.as_str(), Some(body.clone())),
        (Method::DELETE, unlink_path.as_str(), None),
    ];
    for (method, path, body) in requests {
        let anonymous = app
            .send_raw(method.clone(), path, None, None, body.clone())
            .await;
        assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED, "{method}");
        let without_token = app
            .send_raw(method.clone(), path, Some(&jane), None, body)
            .await;
        assert_eq!(without_token.status, StatusCode::FORBIDDEN, "{method}");
    }

    assert_eq!(app.history_rows().await, rows);
    assert_eq!(app.translations("en:alpha").await.languages(), ["de", "en"]);
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_successful_link_changes_per_account_and_day(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let alpha = app.create_article(&jane, "en", "alpha", "Alpha").await;
    let beta = app.create_article(&jane, "de", "beta", "Beta").await;
    let gamma = app.create_article(&jane, "fr", "gamma", "Gamma").await;
    let delta = app.create_article(&jane, "es", "delta", "Delta").await;

    let recent_changes: Vec<&str> = (0..LINK_CHANGES_PER_DAY - 1)
        .map(|index| if index % 2 == 0 { "linked" } else { "unlinked" })
        .collect();
    app.insert_changes(
        jane.user_id,
        [gamma.id(), delta.id()],
        &recent_changes,
        &["linked", "linked", "unlinked"],
    )
    .await;
    app.insert_changes(jane.user_id, [gamma.id(), delta.id()], &["translated"], &[])
        .await;
    let rows = app.history_rows().await;

    let failed = app.link(&jane, "en:alpha", &unknown_uuid()).await;
    assert_eq!(failed.status, StatusCode::BAD_REQUEST);
    let last_allowed = app.link_ok(&jane, "en:alpha", beta.id()).await;
    let group = last_allowed.body["group_id"].as_str().unwrap().to_owned();
    assert_eq!(app.history_rows().await, rows + 1);

    let repeated = app.link_ok(&jane, "en:alpha", beta.id()).await;
    assert_eq!(repeated.body["group_id"], group.as_str());
    assert_eq!(app.history_rows().await, rows + 1);

    let limited = app.link(&jane, "fr:gamma", alpha.id()).await;
    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(limited.headers.contains_key(RETRY_AFTER));
    let limited_unlink = app.unlink(&jane, "en:alpha", &group).await;
    assert_eq!(limited_unlink.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(app.history_rows().await, rows + 1);
    assert_eq!(app.translations("fr:gamma").await.languages(), ["fr"]);

    let other_account = app.link_ok(&john, "fr:gamma", delta.id()).await;
    assert_eq!(other_account.languages(), ["es", "fr"]);
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_a_translation_draft_with_its_source(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let bob = app.sign_in("bob").await;
    let source = app.create_article(&jane, "en", "atlas", "Atlas").await;
    let source_revision = source.revision_id().to_owned();
    let used_created_at = source.body["revision"]["created_at"].clone();

    let created = app
        .translation_draft(
            &bob,
            &source_revision,
            "de",
            "atlas-de",
            &document("Atlas DE"),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let expected_source = json!({ "article_id": source.id(), "revision_id": source_revision });
    assert_eq!(created.body["draft"]["translation_source"], expected_source);
    assert_eq!(created.body["draft"]["language"], "de");
    assert_eq!(created.body["draft"]["article_id"], Value::Null);
    let draft = created.body["draft"]["id"].as_str().unwrap().to_owned();

    let fetched = app
        .read(&format!("/api/v1/drafts/{draft}"), Some(&bob))
        .await;
    assert_eq!(fetched.body["draft"]["translation_source"], expected_source);

    let newer = app
        .publish_revision(&jane, "en:atlas", &source_revision, "Atlas Reloaded")
        .await;
    assert_eq!(newer.body["title"], "Atlas Reloaded");

    let published = app.publish_draft(&bob, &draft, 1).await;
    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
    assert_eq!(published.body["language"], "de");
    let expected_translation_source = json!({
        "article_id": source.id(),
        "revision_id": source_revision,
        "language": "en",
        "slug": "atlas",
        "title": "Atlas",
        "created_at": used_created_at
    });
    assert_eq!(
        published.body["translation_source"],
        expected_translation_source
    );
    assert_eq!(source.body["translation_source"], Value::Null);

    let translation = published.id().to_owned();
    let linked = app.translations(&translation).await;
    assert_eq!(linked.languages(), ["de", "en"]);
    assert!(linked.body["group_id"].is_string());

    let next = app
        .publish_revision(&bob, "de:atlas-de", published.revision_id(), "Atlas DE 2")
        .await;
    let later = app
        .read(
            &format!(
                "/api/v1/articles/{translation}/revisions/{}",
                next.revision_id()
            ),
            None,
        )
        .await;
    assert_eq!(later.status, StatusCode::OK);
    assert_eq!(
        later.body["translation_source"],
        expected_translation_source
    );

    let group = linked.body["group_id"].as_str().unwrap();
    let unlinked = app.unlink(&bob, &translation, group).await;
    assert_eq!(unlinked.status, StatusCode::NO_CONTENT);
    let after = app
        .read(&format!("/api/v1/articles/{translation}"), None)
        .await;
    assert_eq!(
        after.body["translation_source"],
        expected_translation_source
    );

    let history = app.history("de:atlas-de", "").await;
    assert_eq!(kinds(history.changes()), ["unlinked", "translated"]);
    let translated = &history.changes()[1];
    assert_eq!(translated["article"]["article_id"], translation.as_str());
    assert_eq!(translated["linked_article"]["article_id"], source.id());
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_several_translation_drafts_of_one_source(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let bob = app.sign_in("bob").await;
    let source = app.create_article(&jane, "en", "atlas", "Atlas").await;
    let revision = source.revision_id();

    let german = app
        .create_translation_draft(&bob, revision, "de", "atlas-de", "Atlas DE")
        .await;
    let second_german = app
        .create_translation_draft(&bob, revision, "de", "atlas-deutsch", "Atlas Deutsch")
        .await;
    let french = app
        .create_translation_draft(&bob, revision, "fr", "atlas-fr", "Atlas FR")
        .await;

    let listed = app.read("/api/v1/drafts", Some(&bob)).await;
    assert_eq!(listed.status, StatusCode::OK);
    let drafts = listed.body["drafts"].as_array().unwrap();
    assert_eq!(drafts.len(), 3);
    for (draft, language) in [(&german, "de"), (&second_german, "de"), (&french, "fr")] {
        let entry = drafts
            .iter()
            .find(|entry| entry["id"] == draft.as_str())
            .unwrap();
        assert_eq!(entry["language"], language);
        assert_eq!(
            entry["translation_source"],
            json!({ "article_id": source.id(), "revision_id": revision })
        );
    }

    let first = app.publish_draft(&bob, &german, 1).await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.body);
    let taken = app.publish_draft(&bob, &second_german, 1).await;
    assert_eq!(taken.status, StatusCode::CONFLICT);
    assert_eq!(taken.error_code(), "translation_exists");
    assert_eq!(taken.detail("article_id"), first.id());
    let published_french = app.publish_draft(&bob, &french, 1).await;
    assert_eq!(published_french.status, StatusCode::CREATED);
    assert_eq!(
        app.translations("en:atlas").await.languages(),
        ["de", "en", "fr"]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_rejected_translation_drafts_publishable(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let bob = app.sign_in("bob").await;
    let carol = app.sign_in("carol").await;
    let source = app.create_article(&jane, "en", "atlas", "Atlas").await;
    let revision = source.revision_id();
    let existing_german = app
        .publish_translation(&carol, revision, "de", "atlas-de", "Atlas DE")
        .await;
    app.create_article(&carol, "es", "casa", "Casa").await;

    let draft = app
        .create_translation_draft(&bob, revision, "de", "atlas-deutsch", "Atlas Deutsch")
        .await;
    let rows = app.history_rows().await;
    let rejected = app.publish_draft(&bob, &draft, 1).await;
    assert_eq!(rejected.status, StatusCode::CONFLICT);
    assert_eq!(rejected.error_code(), "translation_exists");
    assert_eq!(rejected.detail("article_id"), existing_german.id());
    assert_eq!(app.draft_version(&bob, &draft).await, 1);
    assert_eq!(app.history_rows().await, rows);

    let changed = app
        .change_draft(&bob, &draft, 1, json!({ "language": "fr" }), "Atlas FR")
        .await;
    assert_eq!(changed.status, StatusCode::OK, "{}", changed.body);
    let published = app.publish_draft(&bob, &draft, 2).await;
    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
    assert_eq!(published.body["language"], "fr");
    assert_eq!(
        app.translations("en:atlas").await.languages(),
        ["de", "en", "fr"]
    );

    let spanish = app
        .create_translation_draft(&bob, revision, "es", "casa", "Atlas ES")
        .await;
    let taken = app.publish_draft(&bob, &spanish, 1).await;
    assert_eq!(taken.status, StatusCode::CONFLICT);
    assert_eq!(taken.error_code(), "slug_taken");
    assert_eq!(app.draft_version(&bob, &spanish).await, 1);
    let renamed = app
        .change_draft(&bob, &spanish, 1, json!({ "slug": "atlas-es" }), "Atlas ES")
        .await;
    assert_eq!(renamed.status, StatusCode::OK, "{}", renamed.body);
    let published = app.publish_draft(&bob, &spanish, 2).await;
    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
    assert_eq!(
        app.translations("en:atlas").await.languages(),
        ["de", "en", "es", "fr"]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn answers_a_replayed_translation_publication_with_the_same_result(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let bob = app.sign_in("bob").await;
    let source = app.create_article(&jane, "en", "atlas", "Atlas").await;
    let draft = app
        .create_translation_draft(&bob, source.revision_id(), "de", "atlas-de", "Atlas DE")
        .await;

    let first = app.publish_draft(&bob, &draft, 1).await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.body);
    let rows = app.history_rows().await;
    let replayed = app.publish_draft(&bob, &draft, 1).await;
    assert_eq!(replayed.status, StatusCode::CREATED, "{}", replayed.body);
    assert_eq!(replayed.id(), first.id());
    assert_eq!(replayed.revision_id(), first.revision_id());
    assert_eq!(
        replayed.body["translation_source"],
        first.body["translation_source"]
    );
    assert_eq!(app.history_rows().await, rows);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_translation_sources(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let source = app.create_article(&jane, "en", "atlas", "Atlas").await;
    let undetermined = Uuid::now_v7();
    let undetermined_revision = insert_undetermined_article(
        &app.pool,
        undetermined,
        jane.user_id,
        "zeta",
        "Zeta",
        &document("Zeta"),
    )
    .await
    .to_string();

    let unknown = app
        .translation_draft(&jane, &unknown_uuid(), "de", "atlas-de", &document("A"))
        .await;
    assert_eq!(unknown.status, StatusCode::BAD_REQUEST);
    assert_eq!(unknown.error_code(), "invalid_translation_source");

    let for_article = app
        .write(
            Method::POST,
            "/api/v1/drafts",
            &jane,
            &json!({
                "kind": "article",
                "article_id": source.id(),
                "base_revision_id": source.revision_id(),
                "translation_source_revision_id": source.revision_id(),
                "document": document("Atlas")
            }),
        )
        .await;
    assert_eq!(for_article.status, StatusCode::BAD_REQUEST);
    assert_eq!(for_article.error_code(), "invalid_draft_target");

    let required = app
        .translation_draft(
            &jane,
            &undetermined_revision,
            "de",
            "zeta-de",
            &document("Z"),
        )
        .await;
    assert_eq!(required.status, StatusCode::BAD_REQUEST);
    assert_eq!(required.error_code(), "language_required");
    assert_eq!(required.detail("article_id"), undetermined.to_string());

    let direct = app
        .write(
            Method::POST,
            "/api/v1/articles",
            &jane,
            &json!({
                "slug": "atlas-de",
                "language": "de",
                "translation_source_revision_id": source.revision_id(),
                "document": document("Atlas DE")
            }),
        )
        .await;
    assert_eq!(direct.status, StatusCode::BAD_REQUEST);
    assert_eq!(direct.error_code(), "invalid_request_body");

    let drafts = app.read("/api/v1/drafts", Some(&jane)).await;
    assert!(drafts.body["drafts"].as_array().unwrap().is_empty());
    assert_eq!(app.history_rows().await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn lets_a_translation_draft_keep_media_removed_from_its_source(pool: PgPool) {
    let app = TestApp::with_media(pool);
    let jane = app.sign_in("jane").await;
    let bob = app.sign_in("bob").await;
    let alice = app.sign_in("alice").await;
    grant_administrator(&app.pool, "alice").await.unwrap();
    let media = app.upload_released_image(&jane).await;
    let created = app
        .write(
            Method::POST,
            "/api/v1/articles",
            &jane,
            &json!({
                "slug": "atlas",
                "language": "en",
                "summary": "Create article",
                "document": document_with_figure("Atlas", &media)
            }),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);

    let removed = app
        .write(
            Method::POST,
            &format!("/api/v1/media/{media}/removal"),
            &alice,
            &json!({ "reason": "privacy" }),
        )
        .await;
    assert_eq!(removed.status, StatusCode::NO_CONTENT);

    let with_figure = document_with_figure("Atlas DE", &media);
    let draft = app
        .translation_draft(&bob, created.revision_id(), "de", "atlas-de", &with_figure)
        .await;
    assert_eq!(draft.status, StatusCode::CREATED, "{}", draft.body);

    let unrelated = app
        .write(
            Method::POST,
            "/api/v1/drafts",
            &bob,
            &json!({ "kind": "article", "document": with_figure }),
        )
        .await;
    assert_eq!(unrelated.status, StatusCode::BAD_REQUEST);
    assert_eq!(unrelated.error_code(), "unavailable_media");

    let id = draft.body["draft"]["id"].as_str().unwrap();
    let published = app.publish_draft(&bob, id, 1).await;
    assert_eq!(
        published.status,
        StatusCode::BAD_REQUEST,
        "{}",
        published.body
    );
    assert_eq!(published.error_code(), "unavailable_media");
    assert_eq!(app.draft_version(&bob, id).await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_language_changes_into_a_taken_language(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let alpha = app.create_article(&jane, "en", "alpha", "Alpha").await;
    let beta = app.create_article(&jane, "de", "beta", "Beta").await;
    app.link_ok(&jane, "en:alpha", beta.id()).await;
    let rows = app.history_rows().await;

    let taken = app
        .write(
            Method::PUT,
            "/api/v1/articles/de:beta/language",
            &jane,
            &json!({ "language": "en", "expected_language": "de" }),
        )
        .await;
    assert_eq!(taken.status, StatusCode::CONFLICT, "{}", taken.body);
    assert_eq!(taken.error_code(), "translation_exists");
    assert_eq!(taken.detail("article_id"), alpha.id());
    assert_eq!(app.history_rows().await, rows);

    let free = app
        .write(
            Method::PUT,
            "/api/v1/articles/de:beta/language",
            &jane,
            &json!({ "language": "fr", "expected_language": "de" }),
        )
        .await;
    assert!(free.status.is_success(), "{}", free.body);
    assert_eq!(app.translations("en:alpha").await.languages(), ["en", "fr"]);
}

#[sqlx::test(migrations = "../migrations")]
async fn lets_regional_english_variants_share_a_group(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    app.create_article(&jane, "en", "color", "Color").await;
    let british = app.create_article(&jane, "en-GB", "colour", "Colour").await;
    let american = app
        .create_article(&jane, "en-US", "color-us", "Color US")
        .await;

    app.link_ok(&jane, "en:color", british.id()).await;
    let linked = app.link_ok(&jane, "en:color", american.id()).await;
    assert_eq!(linked.languages(), ["en", "en-GB", "en-US"]);
    assert_eq!(app.translations("en-GB:colour").await.body, linked.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn caches_translations_like_the_article(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    app.create_article(&jane, "en", "alpha", "Alpha").await;
    let beta = app.create_article(&jane, "de", "beta", "Beta").await;
    app.link_ok(&jane, "en:alpha", beta.id()).await;
    let alpha_id = app.read("/api/v1/articles/en:alpha", None).await;
    let alpha_id = alpha_id.id().to_owned();

    for (requested, cache_control) in [
        ("en:alpha", "public, max-age=60"),
        ("en%3Aalpha", "public, max-age=60"),
        (alpha_id.as_str(), "public, no-cache"),
    ] {
        let path = format!("/api/v1/articles/{requested}/translations");
        let response = app.read(&path, None).await;
        assert_eq!(response.status, StatusCode::OK, "{requested}");
        assert_eq!(
            response.headers[CACHE_CONTROL], cache_control,
            "{requested}"
        );
        let tag = response.headers[ETAG].to_str().unwrap();
        let unchanged = app.read_with_tag(&path, tag).await;
        assert_eq!(unchanged.status, StatusCode::NOT_MODIFIED, "{requested}");
        assert_eq!(
            unchanged.headers[CACHE_CONTROL], cache_control,
            "{requested}"
        );
    }

    let missing = app
        .read(
            &format!("/api/v1/articles/{}/translations", unknown_uuid()),
            None,
        )
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_the_history_of_every_group_in_pages(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let alpha = app.create_article(&jane, "en", "alpha", "Alpha").await;
    let beta = app.create_article(&jane, "de", "beta", "Beta").await;
    let gamma = app.create_article(&jane, "fr", "gamma", "Gamma").await;
    let (alpha_id, beta_id, gamma_id) = (alpha.id(), beta.id(), gamma.id());

    let linked = app.link_ok(&jane, "en:alpha", beta_id).await;
    app.link_ok(&jane, "de:beta", gamma_id).await;
    let renamed = app
        .write(
            Method::PUT,
            "/api/v1/articles/en:alpha/slug",
            &jane,
            &json!({
                "slug": "alpha-two",
                "expected_slug": "alpha",
                "expected_language": "en",
                "reason": "Clearer address"
            }),
        )
        .await;
    assert!(renamed.status.is_success(), "{}", renamed.body);
    let group = linked.body["group_id"].as_str().unwrap();
    let unlinked = app.unlink(&jane, "fr:gamma", group).await;
    assert_eq!(unlinked.status, StatusCode::NO_CONTENT);

    let full = app.history("en:alpha-two", "").await;
    assert_eq!(
        kinds(full.changes()),
        ["unlinked", "address", "linked", "linked"]
    );
    assert_eq!(full.changes()[0]["article"]["article_id"], gamma_id);
    assert_eq!(full.changes()[0]["linked_article"], Value::Null);
    assert_eq!(full.changes()[1]["previous_slug"], "alpha");
    assert_eq!(full.changes()[1]["slug"], "alpha-two");
    assert_eq!(members(&full.changes()[2]), sorted(vec![beta_id, gamma_id]));
    assert_eq!(members(&full.changes()[3]), sorted(vec![alpha_id, beta_id]));

    let mut paged = Vec::new();
    let mut query = "?limit=1".to_owned();
    loop {
        let page = app.history("en:alpha-two", &query).await;
        assert_eq!(page.changes().len(), 1);
        paged.extend(page.changes().clone());
        let Some(cursor) = page.body["next_cursor"].as_str() else {
            break;
        };
        query = format!("?limit=1&cursor={cursor}");
    }
    assert!(&paged == full.changes());

    let of_gamma = app.history("fr:gamma", "").await;
    assert_eq!(kinds(of_gamma.changes()), ["unlinked", "linked", "linked"]);
}
