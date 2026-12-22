// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{
    fs::File,
    io::Cursor,
    net::SocketAddr,
    num::NonZeroUsize,
    path::Path,
    sync::Arc,
    time::{Duration, SystemTime},
};

use axum::{
    Router,
    body::{Body, Bytes},
    extract::ConnectInfo,
    http::{
        HeaderMap, Method, Request, StatusCode,
        header::{
            CACHE_CONTROL, CONTENT_LENGTH, CONTENT_SECURITY_POLICY, CONTENT_TYPE, COOKIE, ETAG,
            IF_NONE_MATCH, SET_COOKIE, X_CONTENT_TYPE_OPTIONS,
        },
    },
};
use futures_util::{StreamExt, stream};
use http_body_util::BodyExt;
use hyper_util::{
    rt::{TokioExecutor, TokioIo},
    server::conn::auto::Builder as ConnectionBuilder,
};
use rhemon_api::{
    accounts::{
        EmailVerificationLimits, IdentityId, PasswordHasher, RecipientHashKey, Registration,
        confirm_email_verification, issue_email_verification, register_user,
    },
    app::build_router,
    client_ip::TrustedProxies,
    config::{
        ArticleConfig, EmailVerificationConfig, MediaConfig, RegistrationConfig, S3StorageConfig,
        SessionConfig,
    },
    media::{
        BlobDeletions, MediaCleanup, MediaState, MediaStorage, clean_up_media,
        delete_retired_blobs, process_next_media, retire_unreferenced_blobs,
    },
    permissions::grant_administrator,
    redactions::RedactionRegister,
    state::AppState,
};
use s3s::{auth::SimpleAuth, service::S3ServiceBuilder};
use s3s_fs::FileSystem;
use serde_json::{Value, json};
use sqlx::PgPool;
use tempfile::TempDir;
use tokio::net::TcpListener;
use tower::ServiceExt;
use uuid::Uuid;

const CLIENT: &str = "198.51.100.7";
const PASSWORD: &str = "correct horse battery staple";
const UNLIMITED_REQUESTS: u32 = 1_000;
const CSRF_HEADER: &str = "x-csrf-token";
const VALIDITY: Duration = Duration::from_secs(3600);
const S3_BUCKET: &str = "rhemon-media";
const S3_ACCESS_KEY: &str = "rhemon-test";
const S3_SECRET_KEY: &str = "rhemon-test-secret";
const WAIT_STEP: Duration = Duration::from_millis(20);
const WAIT_ATTEMPTS: u32 = 250;

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";

fn document_with_figures(media: &[&str]) -> Value {
    let figures: Vec<String> = (0..media.len())
        .map(|index| format!("00000000-0000-7000-8000-{:012}", 100 + index))
        .collect();
    let mut children = vec![json!(HEADING)];
    children.extend(figures.iter().map(|id| json!(id)));
    let mut nodes = json!({
        ROOT: { "type": "article", "children": children },
        HEADING: { "type": "heading", "content": [{ "type": "text", "text": "Rhemon" }] }
    });
    for (id, media) in figures.iter().zip(media) {
        nodes[id] = json!({ "type": "figure", "media": media, "alt": "A test image" });
    }
    json!({ "schema": 1, "root": ROOT, "nodes": nodes })
}

fn png(width: u32, height: u32) -> Vec<u8> {
    encode(width, height, image::ImageFormat::Png)
}

fn jpeg(width: u32, height: u32) -> Vec<u8> {
    encode(width, height, image::ImageFormat::Jpeg)
}

fn encode(width: u32, height: u32, format: image::ImageFormat) -> Vec<u8> {
    let image = image::RgbImage::from_fn(width, height, |x, y| {
        image::Rgb([
            u8::try_from(x % 256).unwrap(),
            u8::try_from(y % 256).unwrap(),
            128,
        ])
    });
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, format).unwrap();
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
    bytes: Bytes,
}

impl ApiResponse {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap()
    }

    fn error_code(&self) -> String {
        self.json()["error"]["code"].as_str().unwrap().to_owned()
    }

    fn header(&self, name: impl axum::http::header::AsHeaderName) -> &str {
        self.headers.get(name).unwrap().to_str().unwrap()
    }
}

struct Backend {
    storage: MediaStorage,
    directory: TempDir,
}

impl Backend {
    fn local() -> Self {
        let directory = TempDir::new().unwrap();
        let storage = MediaStorage::local(directory.path()).unwrap();
        Self { storage, directory }
    }

    async fn s3() -> Self {
        let directory = TempDir::new().unwrap();
        std::fs::create_dir(directory.path().join(S3_BUCKET)).unwrap();
        let mut builder = S3ServiceBuilder::new(FileSystem::new(directory.path()).unwrap());
        builder.set_auth(SimpleAuth::from_single(S3_ACCESS_KEY, S3_SECRET_KEY));
        let service = builder.build();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    return;
                };
                let service = service.clone();
                tokio::spawn(async move {
                    let _ = ConnectionBuilder::new(TokioExecutor::new())
                        .serve_connection(TokioIo::new(stream), service)
                        .await;
                });
            }
        });
        let storage = MediaStorage::s3(&S3StorageConfig {
            bucket: S3_BUCKET.to_owned(),
            region: "us-east-1".to_owned(),
            endpoint: Some(format!("http://{address}")),
            access_key_id: S3_ACCESS_KEY.to_owned(),
            secret_access_key: S3_SECRET_KEY.to_owned(),
            virtual_hosted_style: false,
        })
        .unwrap();
        Self { storage, directory }
    }

    fn files_below(&self, folder: &str) -> Vec<std::path::PathBuf> {
        let mut files = Vec::new();
        let mut pending = vec![self.directory.path().to_path_buf()];
        while let Some(path) = pending.pop() {
            for entry in std::fs::read_dir(&path).unwrap() {
                let entry = entry.unwrap();
                let path = entry.path();
                if path.is_dir() {
                    pending.push(path);
                } else if path.components().any(|part| part.as_os_str() == folder) {
                    files.push(path);
                }
            }
        }
        files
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
    media: Arc<MediaState>,
    backend: Backend,
    _register_directory: tempfile::TempDir,
}

impl TestApp {
    fn new(pool: PgPool, backend: Backend) -> Self {
        Self::with_config(pool, backend, &MediaConfig::default())
    }

    fn with_config(pool: PgPool, backend: Backend, config: &MediaConfig) -> Self {
        let media = Arc::new(MediaState::new(backend.storage.clone(), config));
        let register_directory = tempfile::tempdir().unwrap();
        let register = RedactionRegister::local(register_directory.path(), VALIDITY).unwrap();
        let router = build_router(
            app_state(pool.clone())
                .with_media(Arc::clone(&media))
                .with_redaction_register(Arc::new(register)),
        );
        Self {
            router,
            pool,
            media,
            backend,
            _register_directory: register_directory,
        }
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        session: Option<&Session>,
        headers: &[(&str, &str)],
        body: Body,
    ) -> ApiResponse {
        let mut builder = Request::builder().method(method).uri(path);
        if let Some(session) = session {
            builder = builder
                .header(COOKIE, &session.cookie)
                .header(CSRF_HEADER, &session.csrf_token);
        }
        for (name, value) in headers {
            builder = builder.header(*name, *value);
        }
        let mut request = builder.body(body).unwrap();
        let peer = SocketAddr::new(CLIENT.parse().unwrap(), 50_000);
        request.extensions_mut().insert(ConnectInfo(peer));

        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        ApiResponse {
            status,
            headers,
            bytes,
        }
    }

    async fn get(&self, path: &str, session: Option<&Session>) -> ApiResponse {
        self.send(Method::GET, path, session, &[], Body::empty())
            .await
    }

    async fn send_json(
        &self,
        method: Method,
        path: &str,
        session: &Session,
        body: &Value,
    ) -> ApiResponse {
        self.send(
            method,
            path,
            Some(session),
            &[("content-type", "application/json")],
            Body::from(confirm_licence(path, body).to_string()),
        )
        .await
    }

    async fn upload(&self, session: &Session, content_type: &str, data: &[u8]) -> ApiResponse {
        let length = data.len().to_string();
        self.send(
            Method::POST,
            "/api/v1/media",
            Some(session),
            &[("content-type", content_type), ("content-length", &length)],
            Body::from(data.to_vec()),
        )
        .await
    }

    async fn upload_ready(&self, session: &Session, data: &[u8]) -> String {
        let response = self.upload(session, "image/png", data).await;
        assert_eq!(
            response.status,
            StatusCode::ACCEPTED,
            "{:?}",
            response.bytes
        );
        self.process_all().await;
        response.json()["media"]["id"].as_str().unwrap().to_owned()
    }

    async fn release(&self, session: &Session, id: &str) -> ApiResponse {
        self.send(
            Method::POST,
            &format!("/api/v1/media/{id}/release"),
            Some(session),
            &[],
            Body::empty(),
        )
        .await
    }

    async fn release_for_publication(&self, session: &Session, id: &str) {
        let licensed = self
            .send_json(
                Method::PATCH,
                &format!("/api/v1/media/{id}"),
                session,
                &json!({ "license": "CC0-1.0" }),
            )
            .await;
        assert_eq!(licensed.status, StatusCode::OK, "{:?}", licensed.bytes);
        let released = self.release(session, id).await;
        assert_eq!(released.status, StatusCode::OK, "{:?}", released.bytes);
    }

    async fn upload_released(&self, session: &Session, data: &[u8]) -> String {
        let id = self.upload_ready(session, data).await;
        self.release_for_publication(session, &id).await;
        id
    }

    async fn process_all(&self) {
        while process_next_media(&self.pool, &self.media).await.unwrap() {}
    }

    async fn create_article(&self, session: &Session, slug: &str, media: &[&str]) -> ApiResponse {
        let body = json!({
            "slug": slug,
            "language": "en",
            "summary": "Create article",
            "document": document_with_figures(media)
        });
        self.send_json(Method::POST, "/api/v1/articles", session, &body)
            .await
    }

    async fn publish_revision(
        &self,
        session: &Session,
        slug: &str,
        base: &Value,
        media: &[&str],
    ) -> ApiResponse {
        let body = json!({
            "base_revision_id": base,
            "summary": "Update article",
            "document": document_with_figures(media)
        });
        self.send_json(
            Method::POST,
            &format!("/api/v1/articles/en:{slug}/revisions"),
            session,
            &body,
        )
        .await
    }

    async fn sign_in(&self, username: &str) -> Session {
        sign_in(&self.router, &self.pool, username).await
    }

    async fn media_status(&self, id: &str) -> String {
        sqlx::query_scalar("SELECT status FROM media WHERE id = $1")
            .bind(Uuid::parse_str(id).unwrap())
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn media_count(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM media")
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }
}

fn app_state(pool: PgPool) -> AppState {
    let sessions = SessionConfig {
        login_rate_limit_requests: UNLIMITED_REQUESTS,
        login_identifier_limit: UNLIMITED_REQUESTS,
        ..SessionConfig::default()
    };
    AppState::new(
        pool,
        &RegistrationConfig::default(),
        &EmailVerificationConfig::default(),
        &sessions,
        &ArticleConfig::default(),
        TrustedProxies::default(),
        None,
    )
}

async fn sign_in(router: &Router, pool: &PgPool, username: &str) -> Session {
    let hasher = PasswordHasher::new(NonZeroUsize::new(4).unwrap(), 16, VALIDITY);
    let registration = Registration::parse(
        username,
        None,
        &format!("{username}@example.com"),
        PASSWORD.to_owned(),
    )
    .unwrap();
    let user_id = register_user(pool, &hasher, registration, VALIDITY)
        .await
        .unwrap();
    let limits = EmailVerificationLimits {
        per_recipient: UNLIMITED_REQUESTS,
        per_account: UNLIMITED_REQUESTS,
        window: VALIDITY,
    };
    let key = RecipientHashKey::from_hex(&"5e".repeat(32)).unwrap();
    let issued = issue_email_verification(pool, user_id, &limits, &key, VALIDITY)
        .await
        .unwrap();
    confirm_email_verification(pool, issued.token.as_str())
        .await
        .unwrap();

    let body = json!({ "identifier": username, "password": PASSWORD });
    let mut request = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/auth/login")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let peer = SocketAddr::new(CLIENT.parse().unwrap(), 50_000);
    request.extensions_mut().insert(ConnectInfo(peer));
    let response = router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let cookie = response.headers()[SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    Session {
        user_id,
        cookie,
        csrf_token: body["csrf_token"].as_str().unwrap().to_owned(),
    }
}

async fn wait_until<F, Fut>(mut condition: F)
where
    F: FnMut() -> Fut,
    Fut: Future<Output = bool>,
{
    for _ in 0..WAIT_ATTEMPTS {
        if condition().await {
            return;
        }
        tokio::time::sleep(WAIT_STEP).await;
    }
    panic!("condition was not met in time");
}

fn backdate(path: &Path) {
    let old = SystemTime::now() - Duration::from_secs(24 * 3600);
    File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(old)
        .unwrap();
}

async fn assert_upload_and_delivery(app: &TestApp) {
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;

    let uploaded = app.upload(&jane, "image/jpeg", &jpeg(800, 450)).await;
    assert_eq!(
        uploaded.status,
        StatusCode::ACCEPTED,
        "{:?}",
        uploaded.bytes
    );
    assert_eq!(uploaded.header(CACHE_CONTROL), "no-store");
    let media = uploaded.json()["media"].clone();
    assert_eq!(media["status"], "pending");
    assert_eq!(media["visibility"], "unpublished");
    assert_eq!(media["content_type"], "image/jpeg");
    assert!(media.get("owner_id").is_none());
    let id = media["id"].as_str().unwrap().to_owned();
    let path = format!("/api/v1/media/{id}");

    assert_eq!(app.get(&path, None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        app.get(&path, Some(&john)).await.status,
        StatusCode::NOT_FOUND
    );

    assert!(process_next_media(&app.pool, &app.media).await.unwrap());
    assert!(!process_next_media(&app.pool, &app.media).await.unwrap());

    let shown = app.get(&path, Some(&jane)).await;
    assert_eq!(shown.status, StatusCode::OK);
    assert_eq!(shown.header(CACHE_CONTROL), "private, no-store");
    let media = shown.json()["media"].clone();
    assert_eq!(media["status"], "ready");
    assert_eq!(
        (media["width"].clone(), media["height"].clone()),
        (json!(800), json!(450))
    );
    let variants = media["variants"].as_array().unwrap();
    assert_eq!(variants.len(), 2);
    assert_eq!(variants[0]["name"], "small");
    assert_eq!(variants[0]["content_type"], "image/jpeg");
    assert_eq!(
        (variants[0]["width"].clone(), variants[0]["height"].clone()),
        (json!(320), json!(180))
    );
    assert_eq!(variants[1]["name"], "medium");
    assert_eq!(variants[1]["width"], 800);
    let small = variants[0]["url"].as_str().unwrap().to_owned();
    assert_eq!(small, format!("/api/v1/media/{id}/variants/small"));

    let private = app.get(&small, Some(&jane)).await;
    assert_eq!(private.status, StatusCode::OK);
    assert_eq!(private.header(CONTENT_TYPE), "image/jpeg");
    assert_eq!(private.header(CACHE_CONTROL), "private, no-store");
    assert_eq!(
        private.header("cross-origin-resource-policy"),
        "same-origin"
    );
    assert_eq!(private.header(X_CONTENT_TYPE_OPTIONS), "nosniff");
    assert_eq!(
        private.header(CONTENT_SECURITY_POLICY),
        "default-src 'none'; sandbox"
    );
    assert_eq!(
        private.header(CONTENT_LENGTH),
        private.bytes.len().to_string()
    );
    let decoded = image::load_from_memory(&private.bytes).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (320, 180));
    assert_eq!(app.get(&small, None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        app.get(&small, Some(&john)).await.status,
        StatusCode::NOT_FOUND
    );
    let original = format!("/api/v1/media/{id}/variants/original");
    assert_eq!(
        app.get(&original, Some(&jane)).await.status,
        StatusCode::NOT_FOUND
    );

    app.release_for_publication(&jane, &id).await;
    assert_eq!(app.get(&path, None).await.status, StatusCode::NOT_FOUND);
    let created = app.create_article(&jane, "rhemon", &[&id]).await;
    assert_eq!(created.status, StatusCode::CREATED, "{:?}", created.bytes);

    let public = app.get(&path, None).await;
    assert_eq!(public.status, StatusCode::OK);
    assert_eq!(public.header(CACHE_CONTROL), "public, max-age=60");
    assert_eq!(public.json()["media"]["visibility"], "public");
    let delivered = app.get(&small, None).await;
    assert_eq!(delivered.status, StatusCode::OK);
    assert_eq!(delivered.header(CACHE_CONTROL), "public, max-age=60");
    assert_eq!(
        delivered.header("cross-origin-resource-policy"),
        "cross-origin"
    );
    assert_eq!(delivered.bytes, private.bytes);
    let entity_tag = delivered.header(ETAG).to_owned();
    let revalidated = app
        .send(
            Method::GET,
            &small,
            None,
            &[(IF_NONE_MATCH.as_str(), &entity_tag)],
            Body::empty(),
        )
        .await;
    assert_eq!(revalidated.status, StatusCode::NOT_MODIFIED);
    assert!(revalidated.bytes.is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn uploads_and_delivers_media_with_local_storage(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());

    assert_upload_and_delivery(&app).await;

    assert!(app.backend.files_below("staging").is_empty());
    assert_eq!(app.backend.files_below("blobs").len(), 3);
}

#[sqlx::test(migrations = "../migrations")]
async fn uploads_and_delivers_media_with_s3_storage(pool: PgPool) {
    let app = TestApp::new(pool, Backend::s3().await);

    assert_upload_and_delivery(&app).await;

    assert!(app.backend.files_below("staging").is_empty());
    assert_eq!(app.backend.files_below("blobs").len(), 3);
}

#[sqlx::test(migrations = "../migrations")]
async fn cleans_up_staging_with_s3_storage(pool: PgPool) {
    let app = TestApp::new(pool, Backend::s3().await);
    let jane = app.sign_in("jane").await;

    let rejected = app
        .upload(&jane, "image/png", b"\x89PNG\r\n\x1a\n not an image")
        .await;
    assert_eq!(rejected.status, StatusCode::ACCEPTED);
    app.process_all().await;

    assert!(app.backend.files_below("staging").is_empty());
    let cleanup = clean_up_media(&app.pool, &app.media).await.unwrap();
    assert_eq!(cleanup, MediaCleanup::default());
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_a_session_and_csrf_token_for_uploads(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let data = png(16, 16);

    let anonymous = app
        .send(
            Method::POST,
            "/api/v1/media",
            None,
            &[("content-type", "image/png")],
            Body::from(data.clone()),
        )
        .await;
    let without_token = app
        .send(
            Method::POST,
            "/api/v1/media",
            None,
            &[("content-type", "image/png"), ("cookie", &jane.cookie)],
            Body::from(data),
        )
        .await;

    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    assert_eq!(without_token.status, StatusCode::FORBIDDEN);
    assert_eq!(without_token.error_code(), "csrf_token_invalid");
    assert_eq!(app.media_count().await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_files_that_are_not_the_declared_image_type(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;

    let mismatched = app.upload(&jane, "image/png", &jpeg(16, 16)).await;
    let svg = app
        .upload(
            &jane,
            "image/svg+xml",
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
        )
        .await;
    let disguised = app
        .upload(
            &jane,
            "image/webp",
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
        )
        .await;
    let empty = app.upload(&jane, "image/png", b"").await;

    for response in [&mismatched, &svg, &disguised, &empty] {
        assert_eq!(response.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
        assert_eq!(response.error_code(), "unsupported_media_type");
    }
    assert_eq!(app.media_count().await, 0);
    assert!(app.backend.files_below("staging").is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_uploads_above_the_size_limit(pool: PgPool) {
    let config = MediaConfig {
        max_upload_bytes: 1024,
        ..MediaConfig::default()
    };
    let app = TestApp::with_config(pool, Backend::local(), &config);
    let jane = app.sign_in("jane").await;
    let mut data = png(8, 8);
    data.resize(4096, 0);

    let declared = app.upload(&jane, "image/png", &data).await;
    let streamed = app
        .send(
            Method::POST,
            "/api/v1/media",
            Some(&jane),
            &[("content-type", "image/png")],
            Body::from_stream(stream::iter(
                data.chunks(512)
                    .map(|chunk| Ok::<_, std::io::Error>(Bytes::copy_from_slice(chunk)))
                    .collect::<Vec<_>>(),
            )),
        )
        .await;

    assert_eq!(declared.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(streamed.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(app.media_count().await, 0);
    assert!(app.backend.files_below("staging").is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn enforces_media_quotas_per_account(pool: PgPool) {
    let data = png(32, 32);
    let config = MediaConfig {
        quota_items: 2,
        quota_bytes: u64::try_from(data.len() * 3).unwrap(),
        ..MediaConfig::default()
    };
    let app = TestApp::with_config(pool, Backend::local(), &config);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;

    assert_eq!(
        app.upload(&jane, "image/png", &data).await.status,
        StatusCode::ACCEPTED
    );
    assert_eq!(
        app.upload(&jane, "image/png", &data).await.status,
        StatusCode::ACCEPTED
    );
    let exceeded = app.upload(&jane, "image/png", &data).await;

    assert_eq!(exceeded.status, StatusCode::CONFLICT);
    assert_eq!(exceeded.error_code(), "media_quota_exceeded");
    let details = &exceeded.json()["error"]["details"];
    assert_eq!(details["items"], 2);
    assert_eq!(details["quota_items"], 2);
    assert_eq!(details["used_bytes"], data.len() * 2);
    assert_eq!(
        app.upload(&john, "image/png", &data).await.status,
        StatusCode::ACCEPTED
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn counts_byte_quotas_before_uploads_complete(pool: PgPool) {
    let data = png(32, 32);
    let config = MediaConfig {
        quota_bytes: u64::try_from(data.len() * 3 / 2).unwrap(),
        ..MediaConfig::default()
    };
    let app = TestApp::with_config(pool, Backend::local(), &config);
    let jane = app.sign_in("jane").await;

    let (first, second) = tokio::join!(
        app.upload(&jane, "image/png", &data),
        app.upload(&jane, "image/png", &data)
    );

    let mut statuses = [first.status, second.status];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::ACCEPTED, StatusCode::CONFLICT]);
    assert_eq!(app.media_count().await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_concurrent_uploads_and_discards_interrupted_ones(pool: PgPool) {
    let config = MediaConfig {
        account_upload_concurrency: 1,
        ..MediaConfig::default()
    };
    let app = Arc::new(TestApp::with_config(pool, Backend::local(), &config));
    let jane = Arc::new(app.sign_in("jane").await);
    let data = png(32, 32);

    let stalled = {
        let (app, jane) = (Arc::clone(&app), Arc::clone(&jane));
        let first = Bytes::copy_from_slice(&data[..16]);
        tokio::spawn(async move {
            let body = stream::iter([Ok::<_, std::io::Error>(first)]).chain(stream::pending());
            app.send(
                Method::POST,
                "/api/v1/media",
                Some(&jane),
                &[("content-type", "image/png")],
                Body::from_stream(body),
            )
            .await
        })
    };
    wait_until(|| async { app.media_count().await == 1 }).await;

    let rejected = app.upload(&jane, "image/png", &data).await;
    assert_eq!(rejected.status, StatusCode::TOO_MANY_REQUESTS);

    stalled.abort();
    wait_until(|| async { app.media_count().await == 0 }).await;
    assert_eq!(
        app.upload(&jane, "image/png", &data).await.status,
        StatusCode::ACCEPTED
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn marks_images_that_cannot_be_processed_as_failed(pool: PgPool) {
    let config = MediaConfig {
        max_dimension: 64,
        ..MediaConfig::default()
    };
    let app = TestApp::with_config(pool, Backend::local(), &config);
    let jane = app.sign_in("jane").await;
    let mut corrupt = png(32, 32);
    corrupt.truncate(40);

    let invalid = app.upload(&jane, "image/png", &corrupt).await;
    let oversized = app.upload(&jane, "image/png", &png(65, 8)).await;
    app.process_all().await;

    for (response, failure) in [(invalid, "invalid_image"), (oversized, "image_too_large")] {
        let id = response.json()["media"]["id"].as_str().unwrap().to_owned();
        let shown = app.get(&format!("/api/v1/media/{id}"), Some(&jane)).await;
        let media = &shown.json()["media"];
        assert_eq!(media["status"], "failed");
        assert_eq!(media["failure"], failure);
        assert_eq!(media["variants"], json!([]));
        let referenced = app.create_article(&jane, "rhemon", &[&id]).await;
        assert_eq!(referenced.status, StatusCode::BAD_REQUEST);
        assert_eq!(referenced.error_code(), "unavailable_media");
    }
    assert!(app.backend.files_below("staging").is_empty());
    assert!(app.backend.files_below("blobs").is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn deduplicates_files_without_sharing_media(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let data = png(48, 48);

    let first = app.upload_ready(&jane, &data).await;
    let second = app.upload_ready(&john, &data).await;
    let attributed = app
        .send_json(
            Method::PATCH,
            &format!("/api/v1/media/{first}"),
            &jane,
            &json!({ "creator": "Jane", "license": "CC-BY-SA-4.0" }),
        )
        .await;
    assert_eq!(attributed.status, StatusCode::OK);
    assert_eq!(app.release(&jane, &first).await.status, StatusCode::OK);
    let created = app.create_article(&jane, "rhemon", &[&first]).await;
    assert_eq!(created.status, StatusCode::CREATED);

    assert_ne!(first, second);
    assert_eq!(app.backend.files_below("blobs").len(), 2);
    let johns = app
        .get(&format!("/api/v1/media/{second}"), Some(&john))
        .await;
    assert_eq!(johns.json()["media"]["visibility"], "unpublished");
    assert_eq!(johns.json()["media"]["attribution"]["creator"], "");
    assert_eq!(
        app.get(&format!("/api/v1/media/{second}"), None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let charged: Vec<i64> = sqlx::query_scalar("SELECT byte_size FROM media ORDER BY created_at")
        .fetch_all(&app.pool)
        .await
        .unwrap();
    assert_eq!(charged, [i64::try_from(data.len()).unwrap(); 2]);
}

#[sqlx::test(migrations = "../migrations")]
async fn edits_attribution_until_publication(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let id = app.upload_ready(&jane, &png(16, 16)).await;
    let path = format!("/api/v1/media/{id}");

    let updated = app
        .send_json(
            Method::PATCH,
            &path,
            &jane,
            &json!({
                "description": "  A test image  ",
                "creator": "Jane",
                "source_url": "https://example.com/source",
                "license": "CC-BY-SA-4.0"
            }),
        )
        .await;
    assert_eq!(updated.status, StatusCode::OK);
    assert_eq!(updated.header(CACHE_CONTROL), "no-store");
    let media = &updated.json()["media"];
    assert_eq!(media["attribution"]["description"], "A test image");
    assert_eq!(
        media["attribution"]["source_url"],
        "https://example.com/source"
    );
    assert_eq!(media["attribution"]["license"], "CC-BY-SA-4.0");
    assert_eq!(
        media["attribution"]["license_url"],
        "https://creativecommons.org/licenses/by-sa/4.0/"
    );
    let unknown_license = app
        .send_json(
            Method::PATCH,
            &path,
            &jane,
            &json!({ "license": "All rights reserved" }),
        )
        .await;
    assert_eq!(unknown_license.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        unknown_license.json()["error"]["details"]["field"],
        "license"
    );

    let partial = app
        .send_json(Method::PATCH, &path, &jane, &json!({ "source_url": "" }))
        .await;
    assert_eq!(
        partial.json()["media"]["attribution"]["source_url"],
        Value::Null
    );
    assert_eq!(partial.json()["media"]["attribution"]["creator"], "Jane");

    let invalid = app
        .send_json(
            Method::PATCH,
            &path,
            &jane,
            &json!({ "source_url": "javascript:alert(1)" }),
        )
        .await;
    assert_eq!(invalid.status, StatusCode::BAD_REQUEST);
    assert_eq!(invalid.error_code(), "invalid_attribution");
    assert_eq!(invalid.json()["error"]["details"]["field"], "source_url");
    let spoofed = app
        .send_json(
            Method::PATCH,
            &path,
            &jane,
            &json!({ "creator": "Jane\u{202e}" }),
        )
        .await;
    assert_eq!(spoofed.status, StatusCode::BAD_REQUEST);
    let foreign = app
        .send_json(Method::PATCH, &path, &john, &json!({ "creator": "John" }))
        .await;
    assert_eq!(foreign.status, StatusCode::NOT_FOUND);

    let release = format!("/api/v1/media/{id}/release");
    let released = app.release(&jane, &id).await;
    assert_eq!(released.status, StatusCode::OK);
    assert!(released.json()["media"]["released_at"].is_string());
    let locked = app
        .send_json(
            Method::PATCH,
            &path,
            &jane,
            &json!({ "creator": "Jane Doe" }),
        )
        .await;
    assert_eq!(locked.status, StatusCode::CONFLICT);
    assert_eq!(locked.error_code(), "media_released");
    let withdrawn = app
        .send(Method::DELETE, &release, Some(&jane), &[], Body::empty())
        .await;
    assert_eq!(withdrawn.status, StatusCode::OK);
    assert_eq!(withdrawn.json()["media"]["released_at"], Value::Null);
    let reopened = app
        .send_json(
            Method::PATCH,
            &path,
            &jane,
            &json!({ "creator": "Jane Doe" }),
        )
        .await;
    assert_eq!(reopened.status, StatusCode::OK);
    assert_eq!(app.release(&jane, &id).await.status, StatusCode::OK);

    assert_eq!(
        app.create_article(&jane, "rhemon", &[&id]).await.status,
        StatusCode::CREATED
    );
    let kept = app
        .send(Method::DELETE, &release, Some(&jane), &[], Body::empty())
        .await;
    assert_eq!(kept.status, StatusCode::CONFLICT);
    assert_eq!(kept.error_code(), "media_published");
    let frozen = app
        .send_json(
            Method::PATCH,
            &path,
            &jane,
            &json!({ "creator": "Someone else" }),
        )
        .await;
    assert_eq!(frozen.status, StatusCode::CONFLICT);
    assert_eq!(frozen.error_code(), "media_published");
}

#[sqlx::test(migrations = "../migrations")]
async fn checks_media_references_when_publishing(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let pending = app.upload(&jane, "image/png", &png(16, 16)).await;
    let pending = pending.json()["media"]["id"].as_str().unwrap().to_owned();
    let unknown = Uuid::now_v7().to_string();

    let not_ready = app.create_article(&jane, "rhemon", &[&pending]).await;
    assert_eq!(not_ready.status, StatusCode::CONFLICT);
    assert_eq!(not_ready.error_code(), "media_not_ready");
    assert_eq!(not_ready.json()["error"]["details"]["media_id"], pending);

    let foreign = app.create_article(&john, "rhemon", &[&pending]).await;
    let missing = app.create_article(&john, "rhemon", &[&unknown]).await;
    assert_eq!(foreign.status, StatusCode::BAD_REQUEST);
    assert_eq!(foreign.error_code(), "unavailable_media");
    assert_eq!(missing.status, StatusCode::BAD_REQUEST);
    assert_eq!(missing.error_code(), "unavailable_media");
    assert_eq!(
        foreign.json()["error"]["message"],
        missing.json()["error"]["message"]
    );

    app.process_all().await;
    let unreleased = app.create_article(&jane, "rhemon", &[&pending]).await;
    assert_eq!(unreleased.status, StatusCode::CONFLICT);
    assert_eq!(unreleased.error_code(), "media_not_released");
    assert_eq!(unreleased.json()["error"]["details"]["media_id"], pending);
    app.release_for_publication(&jane, &pending).await;
    let created = app.create_article(&jane, "rhemon", &[&pending]).await;
    assert_eq!(created.status, StatusCode::CREATED);
    let reused = app
        .create_article(&john, "johns-article", &[&pending])
        .await;
    assert_eq!(reused.status, StatusCode::CREATED);
    let articles: i64 = sqlx::query_scalar("SELECT count(*) FROM articles")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(articles, 2);
}

#[sqlx::test(migrations = "../migrations")]
async fn background_images_follow_the_rules_of_figures(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let alice = app.sign_in("alice").await;
    grant_administrator(&app.pool, "alice").await.unwrap();
    let image = app.upload_ready(&jane, &png(16, 16)).await;
    let mut document = document_with_figures(&[]);
    for node in [ROOT, HEADING] {
        document["nodes"][node]["style"] =
            json!({ "background": { "image": { "media": image, "fit": "cover" } } });
    }
    let article = |slug: &str| {
        json!({
            "slug": slug, "language": "en", "summary": "Create article", "document": document
        })
    };

    let unreleased = app
        .send_json(Method::POST, "/api/v1/articles", &jane, &article("rhemon"))
        .await;
    assert_eq!(unreleased.status, StatusCode::CONFLICT);
    assert_eq!(unreleased.error_code(), "media_not_released");
    assert_eq!(unreleased.json()["error"]["details"]["media_id"], image);

    app.release_for_publication(&jane, &image).await;
    let created = app
        .send_json(Method::POST, "/api/v1/articles", &jane, &article("rhemon"))
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{:?}", created.bytes);
    let public = app.get(&format!("/api/v1/media/{image}"), None).await;
    assert_eq!(public.status, StatusCode::OK);
    let references: Vec<Uuid> = sqlx::query_scalar("SELECT media_id FROM article_revision_media")
        .fetch_all(&app.pool)
        .await
        .unwrap();
    assert_eq!(references, [Uuid::parse_str(&image).unwrap()]);

    let removal = app
        .send_json(
            Method::POST,
            &format!("/api/v1/media/{image}/removal"),
            &alice,
            &json!({ "reason": "copyright" }),
        )
        .await;
    assert_eq!(removal.status, StatusCode::NO_CONTENT);
    let elsewhere = app
        .send_json(Method::POST, "/api/v1/articles", &jane, &article("other"))
        .await;
    assert_eq!(elsewhere.status, StatusCode::BAD_REQUEST);
    assert_eq!(elsewhere.error_code(), "unavailable_media");
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_media_of_earlier_revisions(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let alice = app.sign_in("alice").await;
    grant_administrator(&app.pool, "alice").await.unwrap();
    let first = app.upload_released(&jane, &png(16, 16)).await;
    let second = app.upload_released(&jane, &png(24, 24)).await;

    let created = app.create_article(&jane, "rhemon", &[&first]).await;
    let root = created.json()["revision"]["id"].clone();
    let replaced = app
        .publish_revision(&jane, "rhemon", &root, &[&second])
        .await;
    assert_eq!(replaced.status, StatusCode::CREATED, "{:?}", replaced.bytes);
    let head = replaced.json()["revision"]["id"].clone();

    let references: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT revision_id, media_id FROM article_revision_media ORDER BY revision_id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    let ids = |revision: &Value, media: &str| {
        (
            Uuid::parse_str(revision.as_str().unwrap()).unwrap(),
            Uuid::parse_str(media).unwrap(),
        )
    };
    assert_eq!(references, [ids(&root, &first), ids(&head, &second)]);
    assert_eq!(
        app.get(&format!("/api/v1/media/{first}"), None)
            .await
            .status,
        StatusCode::OK
    );

    let removal = app
        .send_json(
            Method::POST,
            &format!("/api/v1/media/{second}/removal"),
            &alice,
            &json!({ "reason": "copyright" }),
        )
        .await;
    assert_eq!(removal.status, StatusCode::NO_CONTENT);
    let kept = app
        .publish_revision(&jane, "rhemon", &head, &[&second])
        .await;
    assert_eq!(kept.status, StatusCode::CREATED, "{:?}", kept.bytes);
    let elsewhere = app.create_article(&jane, "other", &[&second]).await;
    assert_eq!(elsewhere.error_code(), "unavailable_media");

    let changes = [
        "DELETE FROM article_revision_media",
        "UPDATE article_revision_media SET media_id = media_id",
        "TRUNCATE article_revision_media",
    ];
    for change in changes {
        assert!(
            sqlx::query(change).execute(&app.pool).await.is_err(),
            "{change}"
        );
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_media_with_permission_and_audit(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let alice = app.sign_in("alice").await;
    let id = app.upload_released(&jane, &png(16, 16)).await;
    let unpublished = app.upload_ready(&jane, &png(20, 20)).await;
    app.create_article(&jane, "rhemon", &[&id]).await;
    let removal = format!("/api/v1/media/{id}/removal");
    let reason = json!({ "reason": "privacy" });

    let denied = app.send_json(Method::POST, &removal, &jane, &reason).await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    assert_eq!(denied.error_code(), "permission_denied");

    grant_administrator(&app.pool, "alice").await.unwrap();
    let invalid = app
        .send_json(
            Method::POST,
            &removal,
            &alice,
            &json!({ "reason": "boring" }),
        )
        .await;
    assert_eq!(invalid.status, StatusCode::BAD_REQUEST);
    for case_reference in ["", "a b", &"a".repeat(101)] {
        let body = json!({ "reason": "privacy", "case_reference": case_reference });
        let invalid = app.send_json(Method::POST, &removal, &alice, &body).await;
        assert_eq!(invalid.status, StatusCode::BAD_REQUEST, "{case_reference}");
        assert_eq!(invalid.error_code(), "invalid_case_reference");
    }
    let with_case = json!({ "reason": "privacy", "case_reference": "2026-000042" });
    for body in [&with_case, &reason] {
        let removed = app.send_json(Method::POST, &removal, &alice, body).await;
        assert_eq!(removed.status, StatusCode::NO_CONTENT);
    }
    let removed_unpublished = app
        .send_json(
            Method::POST,
            &format!("/api/v1/media/{unpublished}/removal"),
            &alice,
            &reason,
        )
        .await;
    assert_eq!(removed_unpublished.status, StatusCode::NO_CONTENT);

    let gone = app.get(&format!("/api/v1/media/{id}"), None).await;
    assert_eq!(gone.status, StatusCode::GONE);
    assert_eq!(gone.error_code(), "media_removed");
    assert_eq!(gone.header(CACHE_CONTROL), "no-store");
    let variant = app
        .get(&format!("/api/v1/media/{id}/variants/small"), None)
        .await;
    assert_eq!(variant.status, StatusCode::GONE);
    assert_eq!(variant.header(CACHE_CONTROL), "no-store");
    let hidden = format!("/api/v1/media/{unpublished}");
    assert_eq!(app.get(&hidden, None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        app.get(&hidden, Some(&alice)).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(app.get(&hidden, Some(&jane)).await.status, StatusCode::GONE);

    let entries: Vec<(Option<Uuid>, String, String, Value)> = sqlx::query_as(
        "SELECT actor_id, action, target_type, details FROM audit_log_entries
         WHERE target_id = $1",
    )
    .bind(Uuid::parse_str(&id).unwrap())
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        entries,
        [(
            Some(alice.user_id.as_uuid()),
            "media.removed".to_owned(),
            "media".to_owned(),
            json!({
                "reason": "privacy",
                "owner_id": jane.user_id.as_uuid(),
                "case_reference": "2026-000042"
            })
        )]
    );
    let details: Value =
        sqlx::query_scalar("SELECT details FROM audit_log_entries WHERE target_id = $1")
            .bind(Uuid::parse_str(&unpublished).unwrap())
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(
        details,
        json!({ "reason": "privacy", "owner_id": jane.user_id.as_uuid() })
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_media_for_the_moderation_team(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let bob = app.sign_in("bob").await;
    let alice = app.sign_in("alice").await;
    let published = app.upload_released(&jane, &png(16, 16)).await;
    let private = app.upload_ready(&jane, &png(20, 20)).await;
    let other = app.upload_ready(&bob, &png(24, 24)).await;
    let created = app.create_article(&jane, "rhemon", &[&published]).await;
    let root = created.json()["revision"]["id"].clone();
    let revised = app
        .publish_revision(&jane, "rhemon", &root, &[&published])
        .await;
    assert_eq!(revised.status, StatusCode::CREATED, "{:?}", revised.bytes);

    let list = "/api/v1/media/moderation";
    assert_eq!(app.get(list, None).await.status, StatusCode::UNAUTHORIZED);
    let denied = app.get(list, Some(&jane)).await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    assert_eq!(denied.error_code(), "permission_denied");

    grant_administrator(&app.pool, "alice").await.unwrap();
    let all = app.get(list, Some(&alice)).await;
    assert_eq!(all.status, StatusCode::OK, "{:?}", all.bytes);
    assert_eq!(all.header(CACHE_CONTROL), "no-store");
    let body = all.json();
    let ids = |page: &Value| -> Vec<String> {
        page["media"]
            .as_array()
            .unwrap()
            .iter()
            .map(|media| media["id"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        ids(&body),
        [&other, &private, &published].map(String::clone)
    );
    assert_eq!(body["next_cursor"], Value::Null);
    for listed in body["media"].as_array().unwrap() {
        let mut fields: Vec<&str> = listed
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        fields.sort_unstable();
        assert_eq!(
            fields,
            [
                "byte_size",
                "content_type",
                "created_at",
                "height",
                "id",
                "owner",
                "released",
                "removal_reason",
                "removed_at",
                "status",
                "used_by",
                "visibility",
                "width"
            ]
        );
    }
    let listed = &body["media"][2];
    assert_eq!(
        listed["owner"],
        json!({ "id": jane.user_id.as_uuid(), "username": "jane" })
    );
    assert_eq!(listed["status"], "ready");
    assert_eq!(listed["visibility"], "public");
    assert_eq!(listed["released"], true);
    assert_eq!(listed["content_type"], "image/png");
    assert_eq!(
        (listed["width"].clone(), listed["height"].clone()),
        (json!(16), json!(16))
    );
    assert_eq!(
        listed["used_by"],
        json!({ "revisions": 2, "articles": 1, "profiles": 0, "capped": false })
    );
    let unused = &body["media"][1];
    assert_eq!(unused["visibility"], "unpublished");
    assert_eq!(unused["released"], false);
    assert_eq!(
        unused["used_by"],
        json!({ "revisions": 0, "articles": 0, "profiles": 0, "capped": false })
    );

    let removal = format!("/api/v1/media/{private}/removal");
    let removed = app
        .send_json(
            Method::POST,
            &removal,
            &alice,
            &json!({ "reason": "privacy" }),
        )
        .await;
    assert_eq!(removed.status, StatusCode::NO_CONTENT);

    let filtered = [
        (format!("?owner={}", bob.user_id.as_uuid()), vec![&other]),
        ("?visibility=unpublished".to_owned(), vec![&other, &private]),
        ("?visibility=public".to_owned(), vec![&published]),
        ("?status=removed".to_owned(), vec![&private]),
        (
            format!("?owner={}&status=ready", jane.user_id.as_uuid()),
            vec![&published],
        ),
    ];
    for (query, expected) in filtered {
        let page = app.get(&format!("{list}{query}"), Some(&alice)).await;
        assert_eq!(page.status, StatusCode::OK, "{query}");
        let expected: Vec<String> = expected.into_iter().cloned().collect();
        assert_eq!(ids(&page.json()), expected, "{query}");
    }
    let removed_entry = app
        .get(&format!("{list}?status=removed"), Some(&alice))
        .await;
    assert_eq!(
        removed_entry.json()["media"][0]["removal_reason"],
        "privacy"
    );
    assert!(removed_entry.json()["media"][0]["removed_at"].is_string());

    let mut paged = Vec::new();
    let mut query = "?limit=1".to_owned();
    loop {
        let page = app
            .get(&format!("{list}{query}"), Some(&alice))
            .await
            .json();
        paged.extend(ids(&page));
        let Some(cursor) = page["next_cursor"].as_str() else {
            break;
        };
        query = format!("?limit=1&cursor={cursor}");
    }
    assert_eq!(paged, ids(&body));

    for (query, code) in [
        ("?owner=jane", "invalid_query"),
        ("?status=hidden", "invalid_status"),
        ("?visibility=secret", "invalid_visibility"),
        ("?cursor=later", "invalid_cursor"),
        ("?limit=0", "invalid_limit"),
    ] {
        let invalid = app.get(&format!("{list}{query}"), Some(&alice)).await;
        assert_eq!(invalid.status, StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(invalid.error_code(), code, "{query}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn cleans_up_abandoned_uploads_and_orphaned_staging(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let queued = app.upload(&jane, "image/png", &png(16, 16)).await;
    let queued = queued.json()["media"]["id"].as_str().unwrap().to_owned();
    let failed = app
        .upload(&jane, "image/png", b"\x89PNG\r\n\x1a\n broken")
        .await;
    let failed = failed.json()["media"]["id"].as_str().unwrap().to_owned();
    sqlx::query("UPDATE media SET available_at = now() + interval '1 hour' WHERE id = $1")
        .bind(Uuid::parse_str(&queued).unwrap())
        .execute(&app.pool)
        .await
        .unwrap();
    app.process_all().await;
    sqlx::query("UPDATE media SET updated_at = now() - interval '2 days' WHERE id = $1")
        .bind(Uuid::parse_str(&failed).unwrap())
        .execute(&app.pool)
        .await
        .unwrap();

    let abandoned = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO media (id, owner_id, status, byte_size, created_at)
         VALUES ($1, $2, 'uploading', 100, now() - interval '1 day')",
    )
    .bind(abandoned)
    .bind(jane.user_id.as_uuid())
    .execute(&app.pool)
    .await
    .unwrap();
    let staging = app.backend.directory.path().join("staging");
    let orphan = Uuid::now_v7();
    for id in [abandoned, orphan] {
        std::fs::write(staging.join(id.to_string()), b"partial").unwrap();
    }
    for file in app.backend.files_below("staging") {
        backdate(&file);
    }

    let cleanup = clean_up_media(&app.pool, &app.media).await.unwrap();

    assert_eq!(
        cleanup,
        MediaCleanup {
            abandoned_uploads: 1,
            failed_media: 1,
            orphaned_staging: 1,
        }
    );
    assert_eq!(app.backend.files_below("staging"), [staging.join(&queued)]);
    assert_eq!(app.media_count().await, 1);
    sqlx::query("UPDATE media SET available_at = now()")
        .execute(&app.pool)
        .await
        .unwrap();
    app.process_all().await;
    assert_eq!(app.media_status(&queued).await, "ready");
}

#[sqlx::test(migrations = "../migrations")]
async fn reports_missing_media_storage(pool: PgPool) {
    let router = build_router(app_state(pool));
    let mut request = Request::builder()
        .uri(format!("/api/v1/media/{}/variants/small", Uuid::now_v7()))
        .body(Body::empty())
        .unwrap();
    let peer = SocketAddr::new(CLIENT.parse().unwrap(), 50_000);
    request.extensions_mut().insert(ConnectInfo(peer));

    let response = router.oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["error"]["code"], "media_unavailable");
}

const ROLE_CHANGES_LOCK_KEY: i64 = 0x6573_6361_7270_726f;

async fn lock_waiters(pool: &PgPool) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM pg_stat_activity
         WHERE datname = current_database() AND wait_event_type = 'Lock'",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn media_visibility(pool: &PgPool, id: &str) -> (String, bool) {
    sqlx::query_as("SELECT visibility, released_at IS NOT NULL FROM media WHERE id = $1")
        .bind(Uuid::parse_str(id).unwrap())
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_removals_after_a_concurrent_permission_revocation(pool: PgPool) {
    let app = Arc::new(TestApp::new(pool, Backend::local()));
    let jane = app.sign_in("jane").await;
    let mona = Arc::new(app.sign_in("mona").await);
    grant_administrator(&app.pool, "mona").await.unwrap();
    let id = app.upload_ready(&jane, &png(16, 16)).await;

    let mut revocation = app.pool.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(ROLE_CHANGES_LOCK_KEY)
        .execute(&mut *revocation)
        .await
        .unwrap();
    sqlx::query("DELETE FROM role_assignments WHERE identity_id = $1")
        .bind(mona.user_id.as_uuid())
        .execute(&mut *revocation)
        .await
        .unwrap();
    let removal = {
        let (app, mona) = (Arc::clone(&app), Arc::clone(&mona));
        let path = format!("/api/v1/media/{id}/removal");
        tokio::spawn(async move {
            app.send_json(Method::POST, &path, &mona, &json!({ "reason": "other" }))
                .await
        })
    };
    wait_until(|| async { lock_waiters(&app.pool).await == 1 }).await;
    revocation.commit().await.unwrap();
    let removal = removal.await.unwrap();

    assert_eq!(removal.status, StatusCode::FORBIDDEN);
    assert_eq!(removal.error_code(), "permission_denied");
    assert_eq!(app.media_status(&id).await, "ready");
    let audited: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_log_entries WHERE action = 'media.removed'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(audited, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_an_explicit_release_with_a_license(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let id = app.upload_ready(&jane, &png(16, 16)).await;
    let pending = app.upload(&jane, "image/png", &png(8, 8)).await;
    let pending = pending.json()["media"]["id"].as_str().unwrap().to_owned();
    let path = format!("/api/v1/media/{id}");

    let unreleased = app.create_article(&jane, "rhemon", &[&id]).await;
    assert_eq!(unreleased.status, StatusCode::CONFLICT);
    assert_eq!(unreleased.error_code(), "media_not_released");
    let unlicensed = app.release(&jane, &id).await;
    assert_eq!(unlicensed.status, StatusCode::CONFLICT);
    assert_eq!(unlicensed.error_code(), "media_license_required");

    app.send_json(
        Method::PATCH,
        &path,
        &jane,
        &json!({ "license": "CC-BY-4.0" }),
    )
    .await;
    let anonymous = app.release(&jane, &id).await;
    assert_eq!(anonymous.error_code(), "media_attribution_required");
    assert_eq!(anonymous.json()["error"]["details"]["field"], "creator");
    app.send_json(
        Method::PATCH,
        &path,
        &jane,
        &json!({ "license": "public-domain" }),
    )
    .await;
    let unsourced = app.release(&jane, &id).await;
    assert_eq!(unsourced.error_code(), "media_attribution_required");
    assert_eq!(unsourced.json()["error"]["details"]["field"], "source_url");

    app.send_json(
        Method::PATCH,
        &path,
        &jane,
        &json!({ "license": "CC-BY-4.0", "creator": "Jane" }),
    )
    .await;
    let released = app.release(&jane, &id).await;
    assert_eq!(released.status, StatusCode::OK);
    assert_eq!(released.header(CACHE_CONTROL), "no-store");
    let repeated = app.release(&jane, &id).await;
    assert_eq!(repeated.status, StatusCode::OK);
    assert_eq!(
        repeated.json()["media"]["released_at"],
        released.json()["media"]["released_at"]
    );
    assert_eq!(app.release(&john, &id).await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        app.release(&jane, &pending).await.error_code(),
        "media_not_ready"
    );
    assert_eq!(app.get(&path, None).await.status, StatusCode::NOT_FOUND);

    let created = app.create_article(&jane, "rhemon", &[&id]).await;
    assert_eq!(created.status, StatusCode::CREATED);
    let public = app.get(&path, None).await;
    assert_eq!(public.status, StatusCode::OK);
    assert_eq!(
        public.json()["media"]["attribution"]["license"],
        "CC-BY-4.0"
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn checks_the_release_inside_the_publication_transaction(pool: PgPool) {
    let app = Arc::new(TestApp::new(pool, Backend::local()));
    let jane = Arc::new(app.sign_in("jane").await);
    let id = app.upload_released(&jane, &png(16, 16)).await;

    let mut withdrawal = app.pool.begin().await.unwrap();
    sqlx::query("UPDATE media SET released_at = NULL WHERE id = $1")
        .bind(Uuid::parse_str(&id).unwrap())
        .execute(&mut *withdrawal)
        .await
        .unwrap();
    let publication = {
        let (app, jane, id) = (Arc::clone(&app), Arc::clone(&jane), id.clone());
        tokio::spawn(async move { app.create_article(&jane, "rhemon", &[&id]).await })
    };
    wait_until(|| async { lock_waiters(&app.pool).await == 1 }).await;
    withdrawal.commit().await.unwrap();
    let publication = publication.await.unwrap();

    assert_eq!(publication.status, StatusCode::CONFLICT);
    assert_eq!(publication.error_code(), "media_not_released");
    assert_eq!(
        media_visibility(&app.pool, &id).await,
        ("unpublished".to_owned(), false)
    );
    let articles: i64 = sqlx::query_scalar("SELECT count(*) FROM articles")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(articles, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_released_media_from_parallel_revisions(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let id = app.upload_released(&jane, &png(16, 16)).await;
    let media = [id.as_str()];

    let (first, second) = tokio::join!(
        app.create_article(&jane, "first", &media),
        app.create_article(&jane, "second", &media)
    );

    assert_eq!(first.status, StatusCode::CREATED, "{:?}", first.bytes);
    assert_eq!(second.status, StatusCode::CREATED, "{:?}", second.bytes);
    assert_eq!(
        media_visibility(&app.pool, &id).await,
        ("public".to_owned(), true)
    );
    let references: i64 = sqlx::query_scalar("SELECT count(*) FROM article_revision_media")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(references, 2);
}

#[sqlx::test(migrations = "../migrations")]
async fn serializes_release_withdrawals_with_publications(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let id = app.upload_released(&jane, &png(16, 16)).await;
    let release = format!("/api/v1/media/{id}/release");
    let media = [id.as_str()];

    let (published, withdrawn) = tokio::join!(
        app.create_article(&jane, "rhemon", &media),
        app.send(Method::DELETE, &release, Some(&jane), &[], Body::empty())
    );

    let state = media_visibility(&app.pool, &id).await;
    match (published.status, withdrawn.status) {
        (StatusCode::CREATED, StatusCode::CONFLICT) => {
            assert_eq!(withdrawn.error_code(), "media_published");
            assert_eq!(state, ("public".to_owned(), true));
        }
        (StatusCode::CONFLICT, StatusCode::OK) => {
            assert_eq!(published.error_code(), "media_not_released");
            assert_eq!(state, ("unpublished".to_owned(), false));
        }
        outcome => panic!("inconsistent outcome {outcome:?}"),
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn registers_identical_blobs_from_parallel_uploads(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let data = png(48, 48);

    let (first, second) = tokio::join!(
        app.upload(&jane, "image/png", &data),
        app.upload(&john, "image/png", &data)
    );
    assert_eq!(first.status, StatusCode::ACCEPTED);
    assert_eq!(second.status, StatusCode::ACCEPTED);
    let (processed_first, processed_second) = tokio::join!(
        process_next_media(&app.pool, &app.media),
        process_next_media(&app.pool, &app.media)
    );
    assert!(processed_first.unwrap() && processed_second.unwrap());

    for response in [&first, &second] {
        let id = response.json()["media"]["id"].as_str().unwrap().to_owned();
        assert_eq!(app.media_status(&id).await, "ready");
    }
    let mut stored: Vec<String> = app
        .backend
        .files_below("blobs")
        .iter()
        .map(|path| path.file_name().unwrap().to_str().unwrap().to_owned())
        .collect();
    stored.sort();
    let registered: Vec<String> = sqlx::query_scalar(
        "SELECT encode(sha256, 'hex') || '-' || generation FROM media_blobs ORDER BY 1",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(stored.len(), 2);
    assert_eq!(stored, registered);
    let unreferenced: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM media_blobs
         WHERE NOT EXISTS (SELECT 1 FROM media WHERE media.sha256 = media_blobs.sha256)
           AND NOT EXISTS (
               SELECT 1 FROM media_variants WHERE media_variants.sha256 = media_blobs.sha256
           )",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(unreferenced, 0);
    assert!(
        sqlx::query("DELETE FROM media_blobs")
            .execute(&app.pool)
            .await
            .is_err()
    );
}

async fn delete_media(app: &TestApp, session: &Session, id: &str) -> ApiResponse {
    app.send(
        Method::DELETE,
        &format!("/api/v1/media/{id}"),
        Some(session),
        &[],
        Body::empty(),
    )
    .await
}

async fn blobs_of(app: &TestApp, id: &str) -> Vec<Vec<u8>> {
    sqlx::query_scalar(
        "SELECT sha256 FROM media WHERE id = $1
         UNION
         SELECT sha256 FROM media_variants WHERE media_id = $1",
    )
    .bind(Uuid::parse_str(id).unwrap())
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

async fn stored_bytes_of(app: &TestApp, blobs: &[Vec<u8>]) -> u64 {
    let bytes: i64 = sqlx::query_scalar(
        "SELECT COALESCE(sum(byte_size), 0)::int8 FROM media_blobs WHERE sha256 = ANY($1)",
    )
    .bind(blobs)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    u64::try_from(bytes).unwrap()
}

async fn blob_rows(app: &TestApp) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM media_blobs")
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

async fn age_blobs(app: &TestApp) {
    sqlx::query("UPDATE media_blobs SET registered_at = now() - interval '2 days'")
        .execute(&app.pool)
        .await
        .unwrap();
}

async fn retire_blobs(app: &TestApp) -> u64 {
    age_blobs(app).await;
    retire_unreferenced_blobs(&app.pool).await.unwrap()
}

async fn delete_after_quarantine(app: &TestApp) -> BlobDeletions {
    sqlx::query("UPDATE media_blob_deletions SET next_attempt_at = now()")
        .execute(&app.pool)
        .await
        .unwrap();
    delete_retired_blobs(&app.pool, &app.media).await.unwrap()
}

async fn blob_file(app: &TestApp, checksum: &[u8]) -> std::path::PathBuf {
    let generation: Uuid =
        sqlx::query_scalar("SELECT generation FROM media_blobs WHERE sha256 = $1")
            .bind(checksum)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    let hex: String = checksum.iter().map(|byte| format!("{byte:02x}")).collect();
    app.backend
        .directory
        .path()
        .join("blobs")
        .join(&hex[..2])
        .join(format!("{hex}-{generation}"))
}

async fn assert_blob_collection(app: &TestApp) {
    let jane = app.sign_in("jane").await;
    let single = app.upload_ready(&jane, &png(64, 48)).await;
    let shared = app.upload_ready(&jane, &png(80, 60)).await;
    let duplicate = app.upload_ready(&jane, &png(80, 60)).await;
    let single_blobs = blobs_of(app, &single).await;
    assert_eq!(single_blobs.len(), 2);
    assert_eq!(
        blobs_of(app, &shared).await,
        blobs_of(app, &duplicate).await
    );
    assert_eq!(app.backend.files_below("blobs").len(), 4);
    let freed = stored_bytes_of(app, &single_blobs).await;

    for id in [&single, &shared] {
        assert_eq!(
            delete_media(app, &jane, id).await.status,
            StatusCode::NO_CONTENT
        );
    }
    assert_eq!(retire_unreferenced_blobs(&app.pool).await.unwrap(), 0);
    assert_eq!(retire_blobs(app).await, 2);
    assert_eq!(blob_rows(app).await, 2);
    assert_eq!(
        delete_retired_blobs(&app.pool, &app.media).await.unwrap(),
        BlobDeletions::default()
    );
    assert_eq!(app.backend.files_below("blobs").len(), 4);

    assert_eq!(
        delete_after_quarantine(app).await,
        BlobDeletions {
            deleted: 2,
            freed_bytes: freed,
            ..BlobDeletions::default()
        }
    );
    assert_eq!(app.backend.files_below("blobs").len(), 2);
    let kept = app
        .get(
            &format!("/api/v1/media/{duplicate}/variants/small"),
            Some(&jane),
        )
        .await;
    assert_eq!(kept.status, StatusCode::OK);

    assert_eq!(retire_blobs(app).await, 0);
    assert_eq!(delete_after_quarantine(app).await, BlobDeletions::default());

    assert_eq!(
        delete_media(app, &jane, &duplicate).await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(retire_blobs(app).await, 2);
    assert_eq!(delete_after_quarantine(app).await.deleted, 2);
    assert!(app.backend.files_below("blobs").is_empty());
    assert_eq!(blob_rows(app).await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn collects_unreferenced_blobs_with_local_storage(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    assert_blob_collection(&app).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn collects_unreferenced_blobs_with_s3_storage(pool: PgPool) {
    let app = TestApp::new(pool, Backend::s3().await);
    assert_blob_collection(&app).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_blobs_of_existing_media(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let alice = app.sign_in("alice").await;
    grant_administrator(&app.pool, "alice").await.unwrap();
    let ready = app.upload_ready(&jane, &png(16, 16)).await;
    let published = app.upload_released(&jane, &png(18, 18)).await;
    let removed = app.upload_released(&jane, &png(20, 20)).await;
    let created = app
        .create_article(&jane, "rhemon", &[&published, &removed])
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{:?}", created.bytes);
    let removal = app
        .send_json(
            Method::POST,
            &format!("/api/v1/media/{removed}/removal"),
            &alice,
            &json!({ "reason": "other" }),
        )
        .await;
    assert_eq!(removal.status, StatusCode::NO_CONTENT);
    let drafted = app.upload_ready(&jane, &png(22, 22)).await;
    let draft = app
        .send_json(
            Method::POST,
            "/api/v1/drafts",
            &jane,
            &json!({ "kind": "article", "document": document_with_figures(&[&drafted]) }),
        )
        .await;
    assert_eq!(draft.status, StatusCode::CREATED, "{:?}", draft.bytes);
    let failed = app.upload_ready(&jane, &png(24, 24)).await;
    sqlx::query("UPDATE media SET status = 'failed', failure = 'processing_failed' WHERE id = $1")
        .bind(Uuid::parse_str(&failed).unwrap())
        .execute(&app.pool)
        .await
        .unwrap();
    let pending = app.upload(&jane, "image/png", &png(26, 26)).await;
    assert_eq!(pending.status, StatusCode::ACCEPTED);
    let rows = blob_rows(&app).await;
    let files = app.backend.files_below("blobs").len();

    let cleanup = clean_up_media(&app.pool, &app.media).await.unwrap();

    assert_eq!(cleanup, MediaCleanup::default());
    assert_eq!(retire_blobs(&app).await, 0);
    assert_eq!(
        delete_after_quarantine(&app).await,
        BlobDeletions::default()
    );
    assert_eq!(blob_rows(&app).await, rows);
    assert_eq!(app.backend.files_below("blobs").len(), files);
    for id in [&ready, &published] {
        let variant = app
            .get(&format!("/api/v1/media/{id}/variants/small"), Some(&jane))
            .await;
        assert_eq!(variant.status, StatusCode::OK);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn skips_blobs_that_are_being_referenced(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let id = app.upload_ready(&jane, &png(16, 16)).await;
    let blobs = blobs_of(&app, &id).await;
    assert_eq!(
        delete_media(&app, &jane, &id).await.status,
        StatusCode::NO_CONTENT
    );
    let files = [
        blob_file(&app, &blobs[0]).await,
        blob_file(&app, &blobs[1]).await,
    ];
    age_blobs(&app).await;

    let mut reference = app.pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM media_blobs WHERE sha256 = $1 FOR KEY SHARE")
        .bind(&blobs[0])
        .execute(&mut *reference)
        .await
        .unwrap();
    assert_eq!(retire_unreferenced_blobs(&app.pool).await.unwrap(), 1);
    assert_eq!(delete_after_quarantine(&app).await.deleted, 1);
    assert!(files[0].exists());
    assert!(!files[1].exists());
    reference.commit().await.unwrap();

    assert_eq!(retire_blobs(&app).await, 1);
    assert_eq!(delete_after_quarantine(&app).await.deleted, 1);
    assert!(app.backend.files_below("blobs").is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn restores_blobs_collected_during_a_concurrent_upload(pool: PgPool) {
    let app = Arc::new(TestApp::new(pool, Backend::local()));
    let jane = Arc::new(app.sign_in("jane").await);
    let image = png(16, 16);
    let id = app.upload_ready(&jane, &image).await;
    let blobs = blobs_of(&app, &id).await;
    assert_eq!(
        delete_media(&app, &jane, &id).await.status,
        StatusCode::NO_CONTENT
    );

    let mut collection = app.pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM media_blobs WHERE sha256 = ANY($1) FOR UPDATE")
        .bind(&blobs)
        .execute(&mut *collection)
        .await
        .unwrap();
    sqlx::query("DELETE FROM media_blobs WHERE sha256 = ANY($1)")
        .bind(&blobs)
        .execute(&mut *collection)
        .await
        .unwrap();
    for file in app.backend.files_below("blobs") {
        std::fs::remove_file(file).unwrap();
    }
    let upload = {
        let (app, jane, image) = (Arc::clone(&app), Arc::clone(&jane), image.clone());
        tokio::spawn(async move { app.upload(&jane, "image/png", &image).await })
    };
    wait_until(|| async { lock_waiters(&app.pool).await == 1 }).await;
    collection.commit().await.unwrap();
    let upload = upload.await.unwrap();
    assert_eq!(upload.status, StatusCode::ACCEPTED, "{:?}", upload.bytes);
    app.process_all().await;

    let reuploaded = upload.json()["media"]["id"].as_str().unwrap().to_owned();
    assert_eq!(blobs_of(&app, &reuploaded).await, blobs);
    for checksum in &blobs {
        assert!(blob_file(&app, checksum).await.exists());
    }
    let variant = app
        .get(
            &format!("/api/v1/media/{reuploaded}/variants/small"),
            Some(&jane),
        )
        .await;
    assert_eq!(variant.status, StatusCode::OK);
    assert_eq!(retire_blobs(&app).await, 0);
}

async fn set_avatar(
    app: &TestApp,
    session: &Session,
    version: i64,
    media: Option<&str>,
) -> ApiResponse {
    app.send_json(
        Method::PATCH,
        "/api/v1/account/profile",
        session,
        &json!({ "version": version, "avatar_media_id": media }),
    )
    .await
}

async fn public_avatar(app: &TestApp, username: &str) -> Value {
    let response = app.get(&format!("/api/v1/users/{username}"), None).await;
    assert_eq!(response.status, StatusCode::OK);
    response.json()["user"]["avatar"].clone()
}

#[sqlx::test(migrations = "../migrations")]
async fn publishes_released_media_as_an_avatar(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let id = app.upload_released(&jane, &png(400, 300)).await;

    let set = set_avatar(&app, &jane, 1, Some(&id)).await;

    assert_eq!(set.status, StatusCode::OK, "{:?}", set.bytes);
    assert_eq!(
        media_visibility(&app.pool, &id).await,
        ("public".to_owned(), true)
    );
    let media = app.get(&format!("/api/v1/media/{id}"), None).await.json();
    let avatar = json!({
        "media_id": id,
        "attribution": media["media"]["attribution"],
        "variants": media["media"]["variants"],
    });
    assert_eq!(set.json()["profile"]["avatar"], avatar);
    assert_eq!(public_avatar(&app, "jane").await, avatar);
    let public = app.get("/api/v1/users/jane", None).await.json();
    let color = &public["user"]["default_avatar_color"];
    assert!(color.as_u64().is_some_and(|color| color < 8), "{color}");
    assert_eq!(&set.json()["profile"]["default_avatar_color"], color);
    let url = avatar["variants"][0]["url"].as_str().unwrap();
    assert_eq!(app.get(url, None).await.status, StatusCode::OK);
    let deleted = delete_media(&app, &jane, &id).await;
    assert_eq!(deleted.status, StatusCode::CONFLICT);

    let renamed = app
        .send_json(
            Method::PATCH,
            "/api/v1/account/profile",
            &jane,
            &json!({ "version": 2, "display_name": "Jane Doe" }),
        )
        .await;
    assert_eq!(renamed.json()["profile"]["avatar"], avatar);
    let cleared = set_avatar(&app, &jane, 3, None).await;
    assert_eq!(cleared.json()["profile"]["avatar"], Value::Null);
    assert_eq!(cleared.json()["profile"]["display_name"], "Jane Doe");
    assert_eq!(public_avatar(&app, "jane").await, Value::Null);
}

async fn assert_publicly_available(app: &TestApp, id: &str, available: bool) {
    let status = if available {
        StatusCode::OK
    } else {
        StatusCode::NOT_FOUND
    };
    for path in [
        format!("/api/v1/media/{id}"),
        format!("/api/v1/media/{id}/variants/small"),
    ] {
        assert_eq!(app.get(&path, None).await.status, status, "{path}");
    }
}

async fn public_library(app: &TestApp, query: &str) -> Vec<String> {
    let page = app.get(&format!("/api/v1/media{query}"), None).await;
    assert_eq!(page.status, StatusCode::OK);
    page.json()["media"]
        .as_array()
        .unwrap()
        .iter()
        .map(|media| media["id"].as_str().unwrap().to_owned())
        .collect()
}

async fn listed_publicly(app: &TestApp, id: &str) -> bool {
    public_library(app, "")
        .await
        .iter()
        .any(|listed| listed == id)
}

#[sqlx::test(migrations = "../migrations")]
async fn withdraws_avatars_without_another_public_use(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let first = app.upload_released(&jane, &png(16, 16)).await;
    let second = app.upload_released(&jane, &png(18, 18)).await;
    set_avatar(&app, &jane, 1, Some(&first)).await;
    assert_publicly_available(&app, &first, true).await;
    let variant = format!("/api/v1/media/{first}/variants/small");
    let entity_tag = app.get(&variant, None).await.header(ETAG).to_owned();
    let draft = app
        .send_json(
            Method::POST,
            "/api/v1/drafts",
            &jane,
            &json!({ "kind": "article", "document": document_with_figures(&[&first]) }),
        )
        .await;
    assert_eq!(draft.status, StatusCode::CREATED, "{:?}", draft.bytes);

    let replaced = set_avatar(&app, &jane, 2, Some(&second)).await;

    assert_eq!(replaced.status, StatusCode::OK, "{:?}", replaced.bytes);
    assert_publicly_available(&app, &first, false).await;
    assert_publicly_available(&app, &second, true).await;
    let revalidated = app
        .send(
            Method::GET,
            &variant,
            None,
            &[("if-none-match", &entity_tag)],
            Body::empty(),
        )
        .await;
    assert_eq!(revalidated.status, StatusCode::NOT_FOUND);
    let own = app.get(&variant, Some(&jane)).await;
    assert_eq!(own.status, StatusCode::OK);
    assert_eq!(own.header(CACHE_CONTROL), "private, no-store");
    let metadata = app
        .get(&format!("/api/v1/media/{first}"), Some(&jane))
        .await
        .json();
    assert_eq!(metadata["media"]["visibility"], "unpublished");
    assert_eq!(metadata["media"]["published_at"], Value::Null);
    assert!(metadata["media"]["released_at"].is_string());

    let restored = set_avatar(&app, &jane, 3, Some(&first)).await;
    assert_eq!(restored.status, StatusCode::OK, "{:?}", restored.bytes);
    assert_publicly_available(&app, &first, true).await;
    assert_publicly_available(&app, &second, false).await;
    let repeated = set_avatar(&app, &jane, 4, Some(&first)).await;
    assert_eq!(repeated.status, StatusCode::OK, "{:?}", repeated.bytes);
    assert_publicly_available(&app, &first, true).await;
    let rejected = set_avatar(&app, &jane, 5, Some(&Uuid::now_v7().to_string())).await;
    assert_eq!(rejected.error_code(), "unavailable_media");
    assert_publicly_available(&app, &first, true).await;

    set_avatar(&app, &jane, 5, None).await;
    assert_publicly_available(&app, &first, false).await;
    let deleted = delete_media(&app, &jane, &second).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_avatars_public_while_articles_use_them(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let id = app.upload_released(&jane, &png(16, 16)).await;
    set_avatar(&app, &jane, 1, Some(&id)).await;
    let created = app.create_article(&jane, "rhemon", &[&id]).await;
    assert_eq!(created.status, StatusCode::CREATED, "{:?}", created.bytes);
    let base = created.json()["revision"]["id"].clone();
    let revised = app.publish_revision(&jane, "rhemon", &base, &[]).await;
    assert_eq!(revised.status, StatusCode::CREATED, "{:?}", revised.bytes);

    set_avatar(&app, &jane, 2, None).await;

    assert_publicly_available(&app, &id, true).await;
    assert!(listed_publicly(&app, &id).await);
}

#[sqlx::test(migrations = "../migrations")]
async fn sees_article_uses_committed_while_an_avatar_is_removed(pool: PgPool) {
    let app = Arc::new(TestApp::new(pool, Backend::local()));
    let jane = Arc::new(app.sign_in("jane").await);
    let id = app.upload_released(&jane, &png(16, 16)).await;
    set_avatar(&app, &jane, 1, Some(&id)).await;
    app.create_article(&jane, "rhemon", &[]).await;

    let mut publication = app.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM media WHERE id = $1 FOR NO KEY UPDATE")
        .bind(Uuid::parse_str(&id).unwrap())
        .execute(&mut *publication)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO article_revision_media (revision_id, media_id)
         SELECT id, $1 FROM article_revisions",
    )
    .bind(Uuid::parse_str(&id).unwrap())
    .execute(&mut *publication)
    .await
    .unwrap();
    let removal = {
        let (app, jane) = (Arc::clone(&app), Arc::clone(&jane));
        tokio::spawn(async move { set_avatar(&app, &jane, 2, None).await })
    };
    wait_until(|| async { lock_waiters(&app.pool).await > 0 }).await;
    publication.commit().await.unwrap();

    assert_eq!(removal.await.unwrap().status, StatusCode::OK);
    assert_eq!(media_visibility(&app.pool, &id).await.0, "public");
}

async fn read_while_the_avatar_is_replaced(
    app: &Arc<TestApp>,
    reader: Option<&Arc<Session>>,
    path: &'static str,
    replaced: &str,
    next: &str,
) -> Value {
    let (replaced, next) = (
        Uuid::parse_str(replaced).unwrap(),
        Uuid::parse_str(next).unwrap(),
    );
    let mut replacement = app.pool.begin().await.unwrap();
    sqlx::query("LOCK TABLE media IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *replacement)
        .await
        .unwrap();
    let response = {
        let (app, reader) = (Arc::clone(app), reader.map(Arc::clone));
        tokio::spawn(async move { app.get(path, reader.as_deref()).await })
    };
    wait_until(|| async { lock_waiters(&app.pool).await > 0 }).await;
    sqlx::query(
        "UPDATE profiles SET avatar_media_id = $2, version = version + 1
         WHERE avatar_media_id = $1",
    )
    .bind(replaced)
    .bind(next)
    .execute(&mut *replacement)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE media
         SET visibility = CASE WHEN id = $2 THEN 'public' ELSE 'unpublished' END,
             published_at = CASE WHEN id = $2 THEN now() END
         WHERE id IN ($1, $2)",
    )
    .bind(replaced)
    .bind(next)
    .execute(&mut *replacement)
    .await
    .unwrap();
    replacement.commit().await.unwrap();

    let response = response.await.unwrap();
    assert_eq!(response.status, StatusCode::OK);
    response.json()
}

#[sqlx::test(migrations = "../migrations")]
async fn shows_a_complete_profile_while_its_avatar_is_replaced(pool: PgPool) {
    let app = Arc::new(TestApp::new(pool, Backend::local()));
    let jane = Arc::new(app.sign_in("jane").await);
    let first = app.upload_released(&jane, &png(16, 16)).await;
    let second = app.upload_released(&jane, &png(24, 24)).await;
    set_avatar(&app, &jane, 1, Some(&first)).await;

    let public =
        read_while_the_avatar_is_replaced(&app, None, "/api/v1/users/jane", &first, &second).await;
    assert!(public["user"]["avatar"]["media_id"] == first.as_str());
    assert!(public_avatar(&app, "jane").await["media_id"] == second.as_str());

    let own = read_while_the_avatar_is_replaced(
        &app,
        Some(&jane),
        "/api/v1/account/profile",
        &second,
        &first,
    )
    .await;
    assert!(own["profile"]["avatar"]["media_id"] == second.as_str());
    assert_eq!(own["profile"]["version"], 3);
    assert!(public_avatar(&app, "jane").await["media_id"] == first.as_str());
}

#[sqlx::test(migrations = "../migrations")]
async fn reserves_media_shown_only_as_an_avatar_for_its_owner(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let alice = app.sign_in("alice").await;
    let id = app.upload_released(&jane, &png(16, 16)).await;
    set_avatar(&app, &jane, 1, Some(&id)).await;
    let draft = json!({ "kind": "article", "document": document_with_figures(&[&id]) });

    assert!(!listed_publicly(&app, &id).await);
    let reused = app.create_article(&alice, "reuse", &[&id]).await;
    assert_eq!(reused.status, StatusCode::BAD_REQUEST);
    assert_eq!(reused.error_code(), "unavailable_media");
    let drafted = app
        .send_json(Method::POST, "/api/v1/drafts", &alice, &draft)
        .await;
    assert_eq!(drafted.status, StatusCode::BAD_REQUEST);
    assert_eq!(drafted.error_code(), "unavailable_media");

    let created = app.create_article(&jane, "rhemon", &[&id]).await;
    assert_eq!(created.status, StatusCode::CREATED, "{:?}", created.bytes);
    assert!(listed_publicly(&app, &id).await);
    let reused = app.create_article(&alice, "reuse", &[&id]).await;
    assert_eq!(reused.status, StatusCode::CREATED, "{:?}", reused.bytes);
}

#[sqlx::test(migrations = "../migrations")]
async fn excludes_media_shown_only_as_an_avatar_from_search(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let id = app.upload_ready(&jane, &png(16, 16)).await;
    let described = app
        .send_json(
            Method::PATCH,
            &format!("/api/v1/media/{id}"),
            &jane,
            &json!({ "description": "Lighthouse at dawn" }),
        )
        .await;
    assert_eq!(described.status, StatusCode::OK, "{:?}", described.bytes);
    app.release_for_publication(&jane, &id).await;
    let set = set_avatar(&app, &jane, 1, Some(&id)).await;
    assert_eq!(set.status, StatusCode::OK, "{:?}", set.bytes);

    assert!(public_library(&app, "?q=lighthouse").await.is_empty());

    let created = app.create_article(&jane, "rhemon", &[&id]).await;
    assert_eq!(created.status, StatusCode::CREATED, "{:?}", created.bytes);
    assert_eq!(public_library(&app, "?q=lighthouse").await, [id]);
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_avatars_by_their_first_article_use(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let avatar = app.upload_released(&jane, &png(16, 16)).await;
    let figure = app.upload_released(&jane, &png(18, 18)).await;
    set_avatar(&app, &jane, 1, Some(&avatar)).await;
    app.create_article(&jane, "first", &[&figure]).await;
    assert_eq!(public_library(&app, "").await, [figure.as_str()]);

    app.create_article(&jane, "second", &[&avatar]).await;
    let expected = [avatar.as_str(), figure.as_str()];
    assert_eq!(public_library(&app, "").await, expected);
    let first = app.get("/api/v1/media?limit=1", None).await.json();
    assert_eq!(first["media"][0]["id"], avatar);
    let cursor = first["next_cursor"].as_str().unwrap();
    let rest = public_library(&app, &format!("?limit=1&cursor={cursor}")).await;
    assert_eq!(rest, [figure.as_str()]);

    app.create_article(&jane, "third", &[&figure]).await;
    assert_eq!(public_library(&app, "").await, expected);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_the_profile_unchanged_when_its_response_cannot_be_loaded(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let id = app.upload_released(&jane, &png(16, 16)).await;
    sqlx::query("ALTER TABLE media_variants RENAME TO unavailable_media_variants")
        .execute(&app.pool)
        .await
        .unwrap();

    let failed = set_avatar(&app, &jane, 1, Some(&id)).await;

    assert_eq!(failed.status, StatusCode::INTERNAL_SERVER_ERROR);
    sqlx::query("ALTER TABLE unavailable_media_variants RENAME TO media_variants")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(media_visibility(&app.pool, &id).await.0, "unpublished");
    let retried = set_avatar(&app, &jane, 1, Some(&id)).await;
    assert_eq!(retried.status, StatusCode::OK, "{:?}", retried.bytes);
    assert_eq!(retried.json()["profile"]["avatar"]["media_id"], id);
}

#[sqlx::test(migrations = "../migrations")]
async fn accepts_only_own_released_media_as_an_avatar(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let alice = app.sign_in("alice").await;
    let foreign = app.upload_released(&alice, &png(16, 16)).await;
    let published = app.upload_released(&alice, &png(18, 18)).await;
    app.create_article(&alice, "rhemon", &[&published]).await;
    let unreleased = app.upload_ready(&jane, &png(20, 20)).await;
    let failed = app.upload(&jane, "image/png", &png(16, 16)[..60]).await;
    let failed = failed.json()["media"]["id"].as_str().unwrap().to_owned();
    app.process_all().await;
    assert_eq!(app.media_status(&failed).await, "failed");
    let pending = app.upload(&jane, "image/png", &png(22, 22)).await;
    let pending = pending.json()["media"]["id"].as_str().unwrap().to_owned();
    let unknown = Uuid::now_v7().to_string();

    let cases = [
        (&foreign, StatusCode::BAD_REQUEST, "unavailable_media"),
        (&published, StatusCode::BAD_REQUEST, "unavailable_media"),
        (&failed, StatusCode::BAD_REQUEST, "unavailable_media"),
        (&unknown, StatusCode::BAD_REQUEST, "unavailable_media"),
        (&pending, StatusCode::CONFLICT, "media_not_ready"),
        (&unreleased, StatusCode::CONFLICT, "media_not_released"),
    ];
    for (id, status, code) in cases {
        let response = set_avatar(&app, &jane, 1, Some(id)).await;
        assert_eq!(response.status, status, "{code}");
        assert_eq!(response.error_code(), code);
        assert_eq!(
            response.json()["error"]["details"],
            json!({ "media_id": id })
        );
    }
    for id in [&foreign, &unreleased] {
        assert_eq!(
            media_visibility(&app.pool, id).await.0,
            "unpublished".to_owned()
        );
    }
    let profile = app.get("/api/v1/account/profile", Some(&jane)).await;
    assert_eq!(profile.json()["profile"]["version"], 1);
    assert_eq!(profile.json()["profile"]["avatar"], Value::Null);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_media_unpublished_when_the_profile_version_is_stale(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let first = app.upload_released(&jane, &png(16, 16)).await;
    let second = app.upload_released(&jane, &png(18, 18)).await;

    let (left, right) = tokio::join!(
        set_avatar(&app, &jane, 1, Some(&first)),
        set_avatar(&app, &jane, 1, Some(&second)),
    );

    let (winner, loser) = if left.status == StatusCode::OK {
        (&first, &second)
    } else {
        (&second, &first)
    };
    let mut statuses = [left.status, right.status];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::CONFLICT]);
    assert_eq!(media_visibility(&app.pool, winner).await.0, "public");
    assert_eq!(media_visibility(&app.pool, loser).await.0, "unpublished");
    assert_eq!(
        public_avatar(&app, "jane").await["media_id"],
        winner.as_str()
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn hides_avatars_whose_media_was_removed(pool: PgPool) {
    let app = TestApp::new(pool, Backend::local());
    let jane = app.sign_in("jane").await;
    let alice = app.sign_in("alice").await;
    grant_administrator(&app.pool, "alice").await.unwrap();
    let id = app.upload_released(&jane, &png(16, 16)).await;
    set_avatar(&app, &jane, 1, Some(&id)).await;

    let removed = app
        .send_json(
            Method::POST,
            &format!("/api/v1/media/{id}/removal"),
            &alice,
            &json!({ "reason": "privacy" }),
        )
        .await;

    assert_eq!(removed.status, StatusCode::NO_CONTENT);
    assert_eq!(public_avatar(&app, "jane").await, Value::Null);
    let own = app.get("/api/v1/account/profile", Some(&jane)).await;
    assert_eq!(own.json()["profile"]["avatar"], Value::Null);
    let again = set_avatar(&app, &jane, 2, Some(&id)).await;
    assert_eq!(again.error_code(), "unavailable_media");
}
