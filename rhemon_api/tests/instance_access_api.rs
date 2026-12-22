// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

#[path = "common/migrations.rs"]
mod migrations;
#[allow(dead_code)]
#[path = "common/moderation.rs"]
mod moderation;

use std::{
    collections::HashSet,
    convert::Infallible,
    io::Cursor,
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    task::Poll,
};

use argon2::{Argon2, PasswordHasher as _};
use axum::{
    body::{Body, Bytes},
    extract::ConnectInfo,
    http::{
        HeaderMap, Method, Request, StatusCode,
        header::{CACHE_CONTROL, CONTENT_TYPE, COOKIE, ETAG, IF_NONE_MATCH},
    },
};
use futures_util::stream;
use http_body_util::BodyExt;
use migrations::{apply_all_migrations, apply_migrations_before};
use moderation::{ApiResponse, PASSWORD, Session, TestApp, document, licence, parse_id};
use rhemon_api::{
    app::build_router,
    client_ip::TrustedProxies,
    config::{
        ArticleConfig, EmailVerificationConfig, MediaConfig, RegistrationConfig, SessionConfig,
    },
    instance::{
        InstanceAccess, RegistrationMode, SettingsChange, SettingsError, admit_account_by_username,
        admit_verified_accounts, awaits_admission, change_settings, read_settings_record,
    },
    media::{MediaState, MediaStorage, process_next_media},
    permissions::grant_administrator,
    state::AppState,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tempfile::TempDir;
use tokio::sync::Barrier;
use tower::ServiceExt;
use uuid::Uuid;

const OPENAPI: &str = include_str!("../../rhemon_docs/openapi.yaml");
const CLIENT: &str = "198.51.100.7";
const INSTANCE: &str = "/api/v1/instance";
const SETTINGS: &str = "/api/v1/instance/settings";
const INVITATION_CHECK: &str = "/api/v1/invitations/check";
const RESOURCE_POLICY: &str = "cross-origin-resource-policy";
const PRIVATE_NO_STORE: &str = "private, no-store";
const EXAMPLE_ID: &str = "00000000-0000-7000-8000-00000000abcd";
const FIGURE: &str = "00000000-0000-7000-8000-000000000003";
const FEWEST_EXPECTED_OPERATIONS: usize = 100;
const INSTANCE_ACCESS_MIGRATION: i64 = 20_261_223_090_000;
const PERMISSIONS_BEFORE_INSTANCE_ACCESS: [&str; 10] = [
    "accounts.restrict",
    "articles.edit_protected",
    "articles.protect",
    "audit_log.read",
    "content.redact",
    "discussions.moderate",
    "media.remove",
    "reports.manage",
    "roles.assign",
    "roles.manage",
];
const ADDED_PERMISSIONS: [&str; 5] = [
    "accounts.admit",
    "bots.manage",
    "instance.configure",
    "invitations.manage",
    "system.view",
];
const CONCURRENT_READERS: usize = 4;
const WITHDRAWAL_ROUNDS: usize = 3;

const OPEN_OPERATIONS: [(&str, &str); 10] = [
    ("GET", INSTANCE),
    ("POST", INVITATION_CHECK),
    ("POST", "/api/v1/auth/register"),
    ("POST", "/api/v1/auth/login"),
    ("POST", "/api/v1/auth/email-verification/confirm"),
    ("POST", "/api/v1/auth/email-verification/resend"),
    ("POST", "/api/v1/auth/password-reset/request"),
    ("POST", "/api/v1/auth/password-reset/confirm"),
    ("GET", "/api/v1/reports/contact"),
    ("POST", "/api/v1/reports"),
];

const OPERATIONS_WITHOUT_ADMISSION: [(&str, &str); 11] = [
    ("GET", "/api/v1/account"),
    ("POST", "/api/v1/account/password"),
    ("GET", "/api/v1/account/export"),
    ("GET", "/api/v1/account/permissions"),
    ("GET", "/api/v1/account/restriction"),
    ("GET", "/api/v1/auth/session"),
    ("POST", "/api/v1/auth/logout"),
    ("GET", "/api/v1/auth/sessions"),
    ("DELETE", "/api/v1/auth/sessions"),
    ("DELETE", "/api/v1/auth/sessions/others"),
    ("DELETE", "/api/v1/auth/sessions/{id}"),
];

#[derive(Debug, PartialEq, Eq, Hash)]
struct Operation {
    method: String,
    path: String,
}

impl Operation {
    fn is_listed_in(&self, operations: &[(&str, &str)]) -> bool {
        operations.contains(&(self.method.as_str(), self.path.as_str()))
    }

    fn method(&self) -> Method {
        self.method.parse().unwrap()
    }

    fn example_path(&self) -> String {
        let segments: Vec<&str> = self
            .path
            .split('/')
            .map(|segment| {
                if segment.starts_with('{') {
                    EXAMPLE_ID
                } else {
                    segment
                }
            })
            .collect();
        segments.join("/")
    }
}

fn documented_operations() -> Vec<Operation> {
    let mut operations = Vec::new();
    let mut path = None;
    for line in OPENAPI
        .lines()
        .skip_while(|line| *line != "paths:")
        .take_while(|line| *line != "components:")
    {
        let Some(key) = line.trim_start().strip_suffix(':') else {
            continue;
        };
        match line.len() - line.trim_start().len() {
            2 => path = Some(key.to_owned()),
            4 if key != "parameters" => operations.push(Operation {
                method: key.to_uppercase(),
                path: path.clone().unwrap(),
            }),
            _ => {}
        }
    }
    operations
}

struct RawResponse {
    status: StatusCode,
    headers: HeaderMap,
    bytes: Bytes,
}

impl RawResponse {
    fn error_code(&self) -> Option<String> {
        let body: Value = serde_json::from_slice(&self.bytes).ok()?;
        body["error"]["code"].as_str().map(str::to_owned)
    }

    fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).map(|value| value.to_str().unwrap())
    }

    fn cache_control(&self) -> Option<&str> {
        self.header(CACHE_CONTROL.as_str())
    }

    #[track_caller]
    fn expect_denial(&self, status: StatusCode, code: &str, context: &str) {
        assert_eq!(self.status, status, "{context}");
        assert_eq!(self.error_code().as_deref(), Some(code), "{context}");
        assert_eq!(self.cache_control(), Some(PRIVATE_NO_STORE), "{context}");
        assert_eq!(self.header(ETAG.as_str()), None, "{context}");
    }
}

async fn request(
    app: &TestApp,
    method: Method,
    path: &str,
    session: Option<&Session>,
    headers: &[(&str, &str)],
    body: Body,
) -> RawResponse {
    let mut builder = Request::builder().method(method).uri(path);
    if let Some(session) = session {
        builder = builder.header(COOKIE, &session.cookie);
    }
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    let mut request = builder.body(body).unwrap();
    let peer = SocketAddr::new(CLIENT.parse().unwrap(), 50_000);
    request.extensions_mut().insert(ConnectInfo(peer));
    let response = app.router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    RawResponse {
        status,
        headers,
        bytes,
    }
}

async fn send_empty(
    app: &TestApp,
    method: Method,
    path: &str,
    session: Option<&Session>,
) -> RawResponse {
    request(app, method, path, session, &[], Body::empty()).await
}

async fn get(app: &TestApp, path: &str, session: Option<&Session>) -> RawResponse {
    send_empty(app, Method::GET, path, session).await
}

async fn revalidate(
    app: &TestApp,
    path: &str,
    session: Option<&Session>,
    entity_tag: &str,
) -> RawResponse {
    let condition = [(IF_NONE_MATCH.as_str(), entity_tag)];
    request(app, Method::GET, path, session, &condition, Body::empty()).await
}

fn watched_body() -> (Body, Arc<AtomicBool>) {
    let read = Arc::new(AtomicBool::new(false));
    let observer = Arc::clone(&read);
    let body = Body::from_stream(stream::poll_fn(
        move |_| -> Poll<Option<Result<Bytes, Infallible>>> {
            observer.store(true, Ordering::SeqCst);
            Poll::Ready(None)
        },
    ));
    (body, read)
}

async fn call_operation(
    app: &TestApp,
    operation: &Operation,
    session: Option<&Session>,
) -> (RawResponse, bool) {
    let (body, read) = watched_body();
    let response = request(
        app,
        operation.method(),
        &operation.example_path(),
        session,
        &[(CONTENT_TYPE.as_str(), "application/json")],
        body,
    )
    .await;
    (response, read.load(Ordering::SeqCst))
}

async fn set_modes(app: &TestApp, access: &str, registration: &str) {
    sqlx::query("UPDATE instance_settings SET access = $1, registration = $2")
        .bind(access)
        .bind(registration)
        .execute(&app.pool)
        .await
        .unwrap();
}

async fn close_instance(app: &TestApp) {
    set_modes(app, "private", "invitation_only").await;
}

async fn admit(app: &TestApp, session: &Session) {
    sqlx::query(
        "INSERT INTO instance_admissions (identity_id, source) VALUES ($1, 'command_line')",
    )
    .bind(session.user_id)
    .execute(&app.pool)
    .await
    .unwrap();
}

async fn withdraw_admission(app: &TestApp, session: &Session) {
    sqlx::query("DELETE FROM instance_admissions WHERE identity_id = $1")
        .bind(session.user_id)
        .execute(&app.pool)
        .await
        .unwrap();
}

async fn administrator(app: &TestApp, username: &str) -> Session {
    let session = app.sign_in(username).await;
    grant_administrator(&app.pool, username).await.unwrap();
    session
}

async fn change(app: &TestApp, session: &Session, body: Value) -> ApiResponse {
    app.write(Method::PATCH, SETTINGS, session, body).await
}

async fn current_modes(app: &TestApp) -> Value {
    app.read(INSTANCE, None).await.expect(StatusCode::OK).body
}

#[sqlx::test(migrations = "../migrations")]
async fn a_private_instance_closes_every_documented_operation(pool: PgPool) {
    let app = TestApp::new(pool);
    let visitor = app.sign_in("visitor").await;
    close_instance(&app).await;
    let operations = documented_operations();
    assert!(operations.len() >= FEWEST_EXPECTED_OPERATIONS);
    let distinct: HashSet<&Operation> = operations.iter().collect();
    assert_eq!(distinct.len(), operations.len());
    for listed in OPEN_OPERATIONS.iter().chain(&OPERATIONS_WITHOUT_ADMISSION) {
        let documented = operations
            .iter()
            .any(|operation| operation.is_listed_in(&[*listed]));
        assert!(documented, "{listed:?}");
    }

    for operation in &operations {
        let context = format!("{operation:?}");
        let (anonymous, anonymous_body_read) = call_operation(&app, operation, None).await;
        if operation.is_listed_in(&OPEN_OPERATIONS) {
            assert_ne!(anonymous.status, StatusCode::UNAUTHORIZED, "{context}");
            assert_ne!(
                anonymous.error_code().as_deref(),
                Some("instance_access_required"),
                "{context}"
            );
            continue;
        }
        assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED, "{context}");
        assert_eq!(
            anonymous.error_code().as_deref(),
            Some("unauthenticated"),
            "{context}"
        );
        assert!(!anonymous_body_read, "{context}");

        let (signed_in, signed_in_body_read) =
            call_operation(&app, operation, Some(&visitor)).await;
        if operation.is_listed_in(&OPERATIONS_WITHOUT_ADMISSION) {
            assert_ne!(signed_in.status, StatusCode::UNAUTHORIZED, "{context}");
            assert_ne!(
                signed_in.error_code().as_deref(),
                Some("instance_access_required"),
                "{context}"
            );
            continue;
        }
        anonymous.expect_denial(StatusCode::UNAUTHORIZED, "unauthenticated", &context);
        signed_in.expect_denial(StatusCode::FORBIDDEN, "instance_access_required", &context);
        assert!(!signed_in_body_read, "{context}");

        if operation.method() == Method::GET {
            let path = operation.example_path();
            for (session, status) in [
                (None, StatusCode::UNAUTHORIZED),
                (Some(&visitor), StatusCode::FORBIDDEN),
            ] {
                let head = send_empty(&app, Method::HEAD, &path, session).await;
                assert_eq!(head.status, status, "HEAD {context}");
                assert_eq!(head.cache_control(), Some(PRIVATE_NO_STORE));
            }
        }
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn accounts_without_admission_keep_their_own_data(pool: PgPool) {
    let app = TestApp::new(pool);
    let visitor = app.sign_in("visitor").await;
    close_instance(&app).await;

    for path in [
        "/api/v1/account",
        "/api/v1/account/permissions",
        "/api/v1/account/restriction",
        "/api/v1/auth/session",
        "/api/v1/auth/sessions",
    ] {
        app.read(path, Some(&visitor)).await.expect(StatusCode::OK);
    }
    app.write(
        Method::DELETE,
        "/api/v1/auth/sessions/others",
        &visitor,
        Value::Null,
    )
    .await
    .expect(StatusCode::OK);
    app.write(Method::POST, "/api/v1/auth/logout", &visitor, Value::Null)
        .await
        .expect(StatusCode::NO_CONTENT);
    app.read("/api/v1/account", Some(&visitor))
        .await
        .expect_error(StatusCode::UNAUTHORIZED, "unauthenticated");
}

#[sqlx::test(migrations = "../migrations")]
async fn unknown_routes_and_wrong_methods_follow_the_gate(pool: PgPool) {
    let app = TestApp::new(pool);
    let member = app.sign_in("member").await;
    admit(&app, &member).await;
    let wrong_methods = [
        (Method::DELETE, "/api/v1/articles"),
        (Method::OPTIONS, "/api/v1/search"),
        (Method::PUT, "/api/v1/reports/contact"),
        (Method::GET, "/api/v1/auth/login"),
    ];
    for (method, path) in wrong_methods.clone() {
        let response = send_empty(&app, method, path, None).await;
        assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED, "{path}");
        assert_eq!(response.cache_control(), None, "{path}");
    }

    close_instance(&app).await;

    for (method, path) in wrong_methods {
        let anonymous = send_empty(&app, method.clone(), path, None).await;
        anonymous.expect_denial(StatusCode::UNAUTHORIZED, "unauthenticated", path);
        let admitted = send_empty(&app, method, path, Some(&member)).await;
        assert_eq!(admitted.status, StatusCode::METHOD_NOT_ALLOWED, "{path}");
        assert_eq!(admitted.cache_control(), Some(PRIVATE_NO_STORE), "{path}");
    }
    for path in ["/", "/api/v1/unknown", "/api/v1/articles/a/b/c/d"] {
        let unknown = get(&app, path, None).await;
        assert_eq!(unknown.status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(unknown.error_code().as_deref(), Some("not_found"));
        assert_eq!(unknown.cache_control(), None, "{path}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn shows_every_combination_of_modes_to_everyone(pool: PgPool) {
    let app = TestApp::new(pool);
    assert_eq!(
        current_modes(&app).await,
        json!({ "access": "public", "registration": "open" })
    );

    for access in ["public", "private"] {
        for registration in ["closed", "invitation_only", "open"] {
            set_modes(&app, access, registration).await;
            let shown = app.read(INSTANCE, None).await.expect(StatusCode::OK);
            assert_eq!(
                shown.body,
                json!({ "access": access, "registration": registration })
            );
            assert_eq!(shown.headers[CACHE_CONTROL], "no-store");
            let head = send_empty(&app, Method::HEAD, INSTANCE, None).await;
            assert_eq!(head.status, StatusCode::OK);
        }
    }
}

struct PublishedContent {
    readable: Vec<String>,
    variant: String,
}

struct MediaApp {
    app: TestApp,
    media: Arc<MediaState>,
    _directory: TempDir,
}

impl MediaApp {
    fn new(pool: PgPool) -> Self {
        let directory = TempDir::new().unwrap();
        let storage = MediaStorage::local(directory.path()).unwrap();
        let media = Arc::new(MediaState::new(storage, &MediaConfig::default()));
        let state = AppState::new(
            pool.clone(),
            &RegistrationConfig::default(),
            &EmailVerificationConfig::default(),
            &SessionConfig::default(),
            &ArticleConfig::default(),
            TrustedProxies::default(),
            None,
        )
        .with_media(Arc::clone(&media));
        Self {
            app: TestApp {
                router: build_router(state),
                pool,
            },
            media,
            _directory: directory,
        }
    }

    async fn upload_released(&self, session: &Session) -> String {
        let current = self.app.read("/api/v1/auth/session", Some(session)).await;
        let csrf_token = current.body["csrf_token"].as_str().unwrap();
        let mut png = Cursor::new(Vec::new());
        image::RgbImage::from_pixel(16, 16, image::Rgb([12, 34, 56]))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let png = png.into_inner();
        let uploaded = request(
            &self.app,
            Method::POST,
            "/api/v1/media",
            Some(session),
            &[
                (CONTENT_TYPE.as_str(), "image/png"),
                ("content-length", &png.len().to_string()),
                ("x-csrf-token", csrf_token),
            ],
            Body::from(png),
        )
        .await;
        assert_eq!(uploaded.status, StatusCode::ACCEPTED);
        let body: Value = serde_json::from_slice(&uploaded.bytes).unwrap();
        let id = body["media"]["id"].as_str().unwrap().to_owned();
        while process_next_media(&self.app.pool, &self.media)
            .await
            .unwrap()
        {}
        let path = format!("/api/v1/media/{id}");
        let attribution = json!({ "license": "CC0-1.0" });
        self.app
            .write(Method::PATCH, &path, session, attribution)
            .await
            .expect(StatusCode::OK);
        self.app
            .write(
                Method::POST,
                &format!("{path}/release"),
                session,
                Value::Null,
            )
            .await
            .expect(StatusCode::OK);
        id
    }

    async fn publish_content(&self, author: &Session, username: &str) -> PublishedContent {
        let app = &self.app;
        let media = self.upload_released(author).await;
        let mut illustrated = document("article", "Harbour");
        illustrated["nodes"][FIGURE] =
            json!({ "type": "figure", "media": media, "alt": "A harbour" });
        let root = illustrated["root"].as_str().unwrap().to_owned();
        illustrated["nodes"][&root]["children"]
            .as_array_mut()
            .unwrap()
            .push(json!(FIGURE));
        let creation = json!({
            "slug": "harbour",
            "language": "en",
            "document": illustrated,
            "licence": licence()
        });
        let created = app
            .write(Method::POST, "/api/v1/articles", author, creation)
            .await
            .expect(StatusCode::CREATED);
        let first = parse_id(&created.body["revision"]["id"]);
        let article = "/api/v1/articles/en:harbour";
        let revision = json!({
            "base_revision_id": first,
            "document": document("article", "Port"),
            "licence": licence()
        });
        let revised = app
            .write(
                Method::POST,
                &format!("{article}/revisions"),
                author,
                revision,
            )
            .await
            .expect(StatusCode::CREATED);
        let second = parse_id(&revised.body["revision"]["id"]);
        let draft = json!({ "kind": "profile", "document": document("profile", "Author") });
        let (method, path, body) = app.prepare_draft(author, draft).await;
        let published = app.write(method, &path, author, body).await;
        assert!(published.status.is_success(), "{}", published.body);

        PublishedContent {
            readable: vec![
                "/api/v1/articles".to_owned(),
                article.to_owned(),
                format!("{article}/revisions"),
                format!("{article}/revisions/{first}"),
                format!("{article}/comparison?from={first}&to={second}"),
                format!("{article}/translations"),
                format!("{article}/protection"),
                format!("{article}/discussion"),
                format!("{article}/language-address-changes"),
                "/api/v1/changes".to_owned(),
                format!("/api/v1/users/{username}"),
                format!("/api/v1/users/{username}/contributions"),
                format!("/api/v1/users/{username}/document"),
                "/api/v1/media".to_owned(),
                format!("/api/v1/media/{media}"),
                format!("/api/v1/media/resolve?ids={media}"),
            ],
            variant: format!("/api/v1/media/{media}/variants/small"),
        }
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn only_a_private_instance_forbids_shared_caching(pool: PgPool) {
    let media_app = MediaApp::new(pool);
    let app = &media_app.app;
    let author = app.sign_in("author").await;
    let visitor = app.sign_in("visitor").await;
    admit(app, &author).await;
    let content = media_app.publish_content(&author, "author").await;
    let paths = || content.readable.iter().chain([&content.variant]);

    let mut entity_tags = Vec::new();
    for path in paths() {
        let public = get(app, path, None).await;
        assert_eq!(public.status, StatusCode::OK, "{path}");
        let cache_control = public.cache_control().unwrap_or_default();
        assert!(cache_control.starts_with("public, "), "{path}");
        entity_tags.push(public.header(ETAG.as_str()).map(str::to_owned));
    }
    let variant = get(app, &content.variant, None).await;
    assert_eq!(variant.header(RESOURCE_POLICY), Some("cross-origin"));

    close_instance(app).await;

    for (path, entity_tag) in paths().zip(&entity_tags) {
        for condition in entity_tag.iter().map(String::as_str).chain(["*"]) {
            revalidate(app, path, None, condition).await.expect_denial(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
                path,
            );
            revalidate(app, path, Some(&visitor), condition)
                .await
                .expect_denial(StatusCode::FORBIDDEN, "instance_access_required", path);
        }

        let admitted = get(app, path, Some(&author)).await;
        assert_eq!(admitted.status, StatusCode::OK, "{path}");
        assert_eq!(admitted.cache_control(), Some(PRIVATE_NO_STORE), "{path}");
        if let Some(entity_tag) = admitted.header(ETAG.as_str()) {
            let unchanged = revalidate(app, path, Some(&author), entity_tag).await;
            assert_eq!(unchanged.status, StatusCode::NOT_MODIFIED, "{path}");
            assert_eq!(unchanged.cache_control(), Some(PRIVATE_NO_STORE), "{path}");
        }
    }
    let variant = get(app, &content.variant, Some(&author)).await;
    assert_eq!(variant.header(RESOURCE_POLICY), Some("same-origin"));
    let missing = get(app, "/api/v1/articles/en:missing", Some(&author)).await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    assert_eq!(missing.cache_control(), Some(PRIVATE_NO_STORE));
}

#[sqlx::test(migrations = "../migrations")]
async fn search_is_closed_on_a_private_instance(pool: PgPool) {
    let app = TestApp::new(pool);
    let member = app.sign_in("member").await;
    let visitor = app.sign_in("visitor").await;
    admit(&app, &member).await;
    let search = "/api/v1/search?q=harbour";
    let public = get(&app, search, None).await;

    close_instance(&app).await;

    get(&app, search, None).await.expect_denial(
        StatusCode::UNAUTHORIZED,
        "unauthenticated",
        search,
    );
    get(&app, search, Some(&visitor)).await.expect_denial(
        StatusCode::FORBIDDEN,
        "instance_access_required",
        search,
    );
    let admitted = get(&app, search, Some(&member)).await;
    assert_eq!(admitted.status, public.status);
    assert_eq!(admitted.bytes, public.bytes);
    assert_eq!(admitted.cache_control(), Some(PRIVATE_NO_STORE));
}

#[sqlx::test(migrations = "../migrations")]
async fn a_withdrawn_admission_ends_access_with_the_next_request(pool: PgPool) {
    let app = TestApp::new(pool);
    let member = app.sign_in("member").await;
    admit(&app, &member).await;
    close_instance(&app).await;
    app.read("/api/v1/articles", Some(&member))
        .await
        .expect(StatusCode::OK);
    app.create_article(&member, "en").await;

    withdraw_admission(&app, &member).await;

    app.read("/api/v1/articles", Some(&member))
        .await
        .expect_error(StatusCode::FORBIDDEN, "instance_access_required");
    app.write(Method::POST, "/api/v1/articles", &member, json!({}))
        .await
        .expect_error(StatusCode::FORBIDDEN, "instance_access_required");
    app.read("/api/v1/account", Some(&member))
        .await
        .expect(StatusCode::OK);

    admit(&app, &member).await;
    app.read("/api/v1/articles", Some(&member))
        .await
        .expect(StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn permissions_do_not_replace_an_admission(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = administrator(&app, "alice").await;
    close_instance(&app).await;

    for path in [SETTINGS, "/api/v1/roles", "/api/v1/audit-log"] {
        app.read(path, Some(&alice))
            .await
            .expect_error(StatusCode::FORBIDDEN, "instance_access_required");
    }
    change(&app, &alice, json!({ "access": "public" }))
        .await
        .expect_error(StatusCode::FORBIDDEN, "instance_access_required");
}

#[sqlx::test(migrations = "../migrations")]
async fn missing_settings_close_the_instance(pool: PgPool) {
    let app = TestApp::new(pool);
    let member = app.sign_in("member").await;
    admit(&app, &member).await;
    sqlx::query("DELETE FROM instance_settings")
        .execute(&app.pool)
        .await
        .unwrap();

    for session in [None, Some(&member)] {
        get(&app, "/api/v1/articles", session).await.expect_denial(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            "articles",
        );
    }
    app.read(INSTANCE, None)
        .await
        .expect_error(StatusCode::INTERNAL_SERVER_ERROR, "internal_error");
    for path in ["/health/live", "/health/ready"] {
        app.read(path, None).await.expect(StatusCode::OK);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn settings_require_their_permission(pool: PgPool) {
    let app = TestApp::new(pool);
    let member = app.sign_in("member").await;
    let closed = json!({ "registration": "closed" });

    app.read(SETTINGS, None)
        .await
        .expect_error(StatusCode::UNAUTHORIZED, "unauthenticated");
    app.read(SETTINGS, Some(&member))
        .await
        .expect_error(StatusCode::FORBIDDEN, "permission_denied");
    app.hold(
        &member,
        &["roles.manage", "accounts.admit", "invitations.manage"],
    )
    .await;
    change(&app, &member, closed.clone())
        .await
        .expect_error(StatusCode::FORBIDDEN, "permission_denied");

    app.hold(&member, &["instance.configure"]).await;
    let forged = request(
        &app,
        Method::PATCH,
        SETTINGS,
        Some(&member),
        &[(CONTENT_TYPE.as_str(), "application/json")],
        Body::from(closed.to_string()),
    )
    .await;
    assert_eq!(forged.status, StatusCode::FORBIDDEN);
    assert_eq!(forged.error_code().as_deref(), Some("csrf_token_invalid"));

    let initial = app
        .read(SETTINGS, Some(&member))
        .await
        .expect(StatusCode::OK);
    assert_eq!(initial.headers[CACHE_CONTROL], "no-store");
    assert_eq!(initial.body["settings"]["access"], "public");
    assert_eq!(initial.body["settings"]["registration"], "open");
    assert_eq!(initial.body["settings"]["updated_by"], Value::Null);
    let changed = change(&app, &member, closed).await.expect(StatusCode::OK);
    assert_eq!(changed.body["settings"]["registration"], "closed");
    assert_eq!(
        changed.body["settings"]["updated_by"],
        json!({ "id": member.id(), "username": "member" })
    );
    assert_eq!(app.read(SETTINGS, Some(&member)).await.body, changed.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_settings(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = administrator(&app, "alice").await;

    for body in [
        json!("private"),
        json!({ "access": "secret" }),
        json!({ "registration": "invitation-only" }),
        json!({ "access": "public", "visibility": "public" }),
    ] {
        change(&app, &alice, body)
            .await
            .expect_error(StatusCode::BAD_REQUEST, "invalid_request_body");
    }
    change(&app, &alice, json!({}))
        .await
        .expect_error(StatusCode::BAD_REQUEST, "invalid_instance_settings");
    assert!(app.audit_entries(Uuid::nil()).await.is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn records_only_actual_changes(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = administrator(&app, "alice").await;
    admit(&app, &alice).await;

    let same = json!({ "access": "public", "registration": "open" });
    let unchanged = change(&app, &alice, same).await.expect(StatusCode::OK);
    assert_eq!(unchanged.body["settings"]["updated_by"], Value::Null);
    assert!(app.audit_entries(Uuid::nil()).await.is_empty());

    let private = json!({ "access": "private", "registration": "invitation_only" });
    change(&app, &alice, private.clone())
        .await
        .expect(StatusCode::OK);
    assert_eq!(current_modes(&app).await, private);
    change(&app, &alice, json!({ "access": "public" }))
        .await
        .expect(StatusCode::OK);

    let entry = |action: &str, previous: &str, current: &str| {
        (
            action.to_owned(),
            Some(alice.id()),
            "instance".to_owned(),
            json!({ "previous": previous, "current": current }),
        )
    };
    assert_eq!(
        app.audit_entries(Uuid::nil()).await,
        [
            entry("instance.access_changed", "public", "private"),
            entry("instance.registration_changed", "open", "invitation_only"),
            entry("instance.access_changed", "private", "public"),
        ]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn closing_the_instance_needs_an_admitted_caller_and_administrator(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = administrator(&app, "alice").await;
    let operator = app.sign_in("operator").await;
    app.hold(&operator, &["instance.configure"]).await;
    let private = json!({ "access": "private", "registration": "closed" });
    let public = json!({ "access": "public", "registration": "open" });

    for caller in [&alice, &operator] {
        change(&app, caller, private.clone())
            .await
            .expect_error(StatusCode::CONFLICT, "own_admission_missing");
    }
    admit(&app, &operator).await;
    change(&app, &operator, private.clone())
        .await
        .expect_error(StatusCode::CONFLICT, "last_administrator");
    assert_eq!(current_modes(&app).await, public);
    assert!(app.audit_entries(Uuid::nil()).await.is_empty());

    admit(&app, &alice).await;
    change(&app, &operator, private.clone())
        .await
        .expect(StatusCode::OK);
    assert_eq!(current_modes(&app).await, private);
    app.read(SETTINGS, Some(&alice))
        .await
        .expect(StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn waits_for_registrations_that_rely_on_the_settings(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = administrator(&app, "alice").await;
    let mut registration = app.pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM instance_settings FOR SHARE")
        .execute(&mut *registration)
        .await
        .unwrap();

    let closing = tokio::spawn({
        let app = app.clone();
        async move { change(&app, &alice, json!({ "registration": "closed" })).await }
    });
    app.wait_for_lock_waiters(1).await;
    assert_eq!(current_modes(&app).await["registration"], "open");
    registration.commit().await.unwrap();

    closing.await.unwrap().expect(StatusCode::OK);
    assert_eq!(current_modes(&app).await["registration"], "closed");
}

#[sqlx::test(migrations = "../migrations")]
async fn the_command_line_needs_an_admitted_administrator_to_close_the_instance(pool: PgPool) {
    let app = TestApp::new(pool);
    let set_access = |access| SettingsChange {
        access: Some(access),
        registration: None,
    };
    let close = set_access(InstanceAccess::Private);

    let refused = change_settings(&app.pool, None, close).await.unwrap_err();
    assert!(matches!(refused, SettingsError::Authority(_)), "{refused}");
    assert!(refused.leaves_no_administrator());
    let alice = administrator(&app, "alice").await;
    assert!(change_settings(&app.pool, None, close).await.is_err());
    assert_eq!(current_modes(&app).await["access"], "public");

    admit(&app, &alice).await;
    let closed = change_settings(&app.pool, None, close).await.unwrap();
    assert_eq!(closed.access, InstanceAccess::Private);
    assert_eq!(closed.registration, RegistrationMode::Open);

    withdraw_admission(&app, &alice).await;
    change_settings(&app.pool, None, set_access(InstanceAccess::Public))
        .await
        .unwrap();
    let record = read_settings_record(&app.pool, None).await.unwrap();
    assert_eq!(record.access, InstanceAccess::Public);

    let entries = app.audit_entries(Uuid::nil()).await;
    assert_eq!(entries.len(), 2);
    let (action, actor, _, details) = &entries[0];
    assert_eq!(action, "instance.access_changed");
    assert_eq!(*actor, None);
    assert_eq!(
        *details,
        json!({ "previous": "public", "current": "private", "source": "command_line" })
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn administrators_without_admission_do_not_count_on_a_private_instance(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = administrator(&app, "alice").await;
    let bob = administrator(&app, "bob").await;
    admit(&app, &alice).await;
    let role: Uuid = sqlx::query_scalar("SELECT id FROM roles WHERE name = 'Administrator'")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let assignment_of =
        |session: &Session| format!("/api/v1/identities/{}/roles/{role}", session.id());
    close_instance(&app).await;

    app.write(Method::DELETE, &assignment_of(&alice), &alice, Value::Null)
        .await
        .expect_error(StatusCode::CONFLICT, "last_administrator");
    admit(&app, &bob).await;
    app.write(Method::DELETE, &assignment_of(&alice), &alice, Value::Null)
        .await
        .expect(StatusCode::NO_CONTENT);
    app.write(Method::PUT, &assignment_of(&alice), &bob, Value::Null)
        .await
        .expect(StatusCode::NO_CONTENT);

    set_modes(&app, "public", "open").await;
    withdraw_admission(&app, &alice).await;
    app.write(Method::DELETE, &assignment_of(&bob), &bob, Value::Null)
        .await
        .expect(StatusCode::NO_CONTENT);
}

#[sqlx::test(migrations = "../migrations")]
async fn restrictions_keep_an_admitted_administrator(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = administrator(&app, "alice").await;
    let bob = administrator(&app, "bob").await;
    administrator(&app, "carol").await;
    for session in [&alice, &bob] {
        admit(&app, session).await;
    }
    sqlx::query("UPDATE users SET verification_deadline = now() + interval '1 hour' WHERE id = $1")
        .bind(alice.user_id)
        .execute(&app.pool)
        .await
        .unwrap();
    close_instance(&app).await;
    let restrictions = format!("/api/v1/identities/{}/restrictions", bob.id());
    let notice = json!({ "reason": "Repeated vandalism" });

    app.write(Method::POST, &restrictions, &alice, notice.clone())
        .await
        .expect_error(StatusCode::CONFLICT, "last_administrator");

    set_modes(&app, "public", "open").await;
    app.write(Method::POST, &restrictions, &alice, notice)
        .await
        .expect(StatusCode::CREATED);
}

#[sqlx::test(migrations = "../migrations")]
async fn a_withdrawal_during_requests_ends_access_once_committed(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = administrator(&app, "alice").await;
    let member = app.sign_in("member").await;
    admit(&app, &alice).await;
    close_instance(&app).await;
    let admission = format!("/api/v1/instance/admissions/{}", member.id());

    for _ in 0..WITHDRAWAL_ROUNDS {
        admit(&app, &member).await;
        let withdrawn = Arc::new(AtomicBool::new(false));
        let reading = Arc::new(Barrier::new(CONCURRENT_READERS + 1));
        let readers: Vec<_> = (0..CONCURRENT_READERS)
            .map(|_| {
                let (app, member) = (app.clone(), member.clone());
                let (withdrawn, reading) = (withdrawn.clone(), reading.clone());
                tokio::spawn(async move {
                    let mut responses =
                        vec![(false, app.read("/api/v1/articles", Some(&member)).await)];
                    reading.wait().await;
                    loop {
                        let started_after_withdrawal = withdrawn.load(Ordering::SeqCst);
                        let response = app.read("/api/v1/articles", Some(&member)).await;
                        responses.push((started_after_withdrawal, response));
                        if started_after_withdrawal {
                            return responses;
                        }
                    }
                })
            })
            .collect();
        reading.wait().await;

        app.write(Method::DELETE, &admission, &alice, Value::Null)
            .await
            .expect(StatusCode::NO_CONTENT);
        withdrawn.store(true, Ordering::SeqCst);

        for reader in readers {
            let responses = reader.await.unwrap();
            let first_refusal = responses
                .iter()
                .position(|(_, response)| response.status == StatusCode::FORBIDDEN)
                .unwrap();
            for (started_after_withdrawal, response) in &responses[..first_refusal] {
                assert!(!started_after_withdrawal);
                assert_eq!(response.status, StatusCode::OK, "{}", response.body);
            }
            for (_, response) in &responses[first_refusal..] {
                assert_eq!(
                    (response.status, &response.body["error"]["code"]),
                    (StatusCode::FORBIDDEN, &json!("instance_access_required"))
                );
            }
        }
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn the_command_line_reopens_a_private_instance_without_admitted_administrators(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = administrator(&app, "alice").await;
    admit(&app, &alice).await;
    change(
        &app,
        &alice,
        json!({ "access": "private", "registration": "closed" }),
    )
    .await
    .expect(StatusCode::OK);
    for statement in [
        "DELETE FROM instance_admissions",
        "DELETE FROM role_assignments",
    ] {
        sqlx::query(statement).execute(&app.pool).await.unwrap();
    }
    app.read(SETTINGS, Some(&alice))
        .await
        .expect_error(StatusCode::FORBIDDEN, "instance_access_required");
    app.read("/api/v1/articles", None)
        .await
        .expect(StatusCode::UNAUTHORIZED);

    assert!(
        grant_administrator(&app.pool, "alice")
            .await
            .unwrap()
            .newly_assigned
    );
    assert!(awaits_admission(&app.pool, "alice").await.unwrap());
    assert!(admit_account_by_username(&app.pool, "alice").await.unwrap());
    assert!(!awaits_admission(&app.pool, "alice").await.unwrap());
    app.read(SETTINGS, Some(&alice))
        .await
        .expect(StatusCode::OK);
    let reopen = SettingsChange {
        access: Some(InstanceAccess::Public),
        registration: None,
    };
    change_settings(&app.pool, None, reopen).await.unwrap();

    assert_eq!(
        current_modes(&app).await,
        json!({ "access": "public", "registration": "closed" })
    );
    app.read("/api/v1/articles", None)
        .await
        .expect(StatusCode::OK);
}

async fn insert_account_before_instance_access(pool: &PgPool, username: &str) -> Uuid {
    let id = Uuid::now_v7();
    let address = format!("{username}@example.com");
    let password_hash = Argon2::default()
        .hash_password(PASSWORD.as_bytes())
        .unwrap()
        .to_string();
    sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, 'user', $2)")
        .bind(id)
        .bind(username)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO users (id, verification_deadline) VALUES ($1, NULL)")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO profiles (identity_id, display_name) VALUES ($1, $2)")
        .bind(id)
        .bind(username)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO user_emails
             (id, user_id, address, normalized_address, is_primary, verified_at)
         VALUES (gen_random_uuid(), $1, $2, $2, true, now())",
    )
    .bind(id)
    .bind(&address)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO password_credentials (user_id, password_hash) VALUES ($1, $2)")
        .bind(id)
        .bind(password_hash)
        .execute(pool)
        .await
        .unwrap();
    id
}

async fn assign_administrator_before_instance_access(pool: &PgPool, identity: Uuid) {
    let role = Uuid::now_v7();
    sqlx::query("INSERT INTO roles (id, name) VALUES ($1, 'Administrator')")
        .bind(role)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO role_permissions (role_id, permission) SELECT $1, unnest($2::text[])")
        .bind(role)
        .bind(PERMISSIONS_BEFORE_INSTANCE_ACCESS)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO role_assignments (identity_id, role_id) VALUES ($1, $2)")
        .bind(identity)
        .bind(role)
        .execute(pool)
        .await
        .unwrap();
}

#[sqlx::test(migrations = false)]
async fn existing_instances_stay_public_and_open_after_the_upgrade(pool: PgPool) {
    apply_migrations_before(&pool, INSTANCE_ACCESS_MIGRATION).await;
    let alice = insert_account_before_instance_access(&pool, "alice").await;
    insert_account_before_instance_access(&pool, "reader").await;
    assign_administrator_before_instance_access(&pool, alice).await;

    apply_all_migrations(&pool).await;

    let stored: (String, String, i64, i64) = sqlx::query_as(
        "SELECT access, registration,
                (SELECT count(*) FROM instance_admissions),
                (SELECT count(*) FROM instance_invitations)
         FROM instance_settings",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(stored, ("public".to_owned(), "open".to_owned(), 0, 0));
    let app = TestApp::new(pool);
    assert_eq!(
        current_modes(&app).await,
        json!({ "access": "public", "registration": "open" })
    );

    let reader = app.log_in("reader").await;
    let article = app.create_article(&reader, "en").await;
    app.read(&format!("/api/v1/articles/{article}"), None)
        .await
        .expect(StatusCode::OK);
    app.read("/api/v1/articles", Some(&reader))
        .await
        .expect(StatusCode::OK);
    app.sign_in("newcomer").await;

    let alice = app.log_in("alice").await;
    app.read("/api/v1/roles", Some(&alice))
        .await
        .expect(StatusCode::OK);
    app.read(SETTINGS, Some(&alice))
        .await
        .expect(StatusCode::FORBIDDEN);
    let grant = grant_administrator(&app.pool, "alice").await.unwrap();
    let added: Vec<&str> = grant
        .added_permissions
        .iter()
        .map(|permission| permission.key())
        .collect();
    assert_eq!(added, ADDED_PERMISSIONS);
    app.read(SETTINGS, Some(&alice))
        .await
        .expect(StatusCode::OK);

    let private = json!({ "access": "private" });
    change(&app, &alice, private.clone())
        .await
        .expect_error(StatusCode::CONFLICT, "own_admission_missing");
    assert_eq!(admit_verified_accounts(&app.pool).await.unwrap(), 3);
    change(&app, &alice, private).await.expect(StatusCode::OK);
    app.read(&format!("/api/v1/articles/{article}"), Some(&reader))
        .await
        .expect(StatusCode::OK);
}
