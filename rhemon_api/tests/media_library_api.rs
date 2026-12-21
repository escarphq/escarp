// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{io::Cursor, net::SocketAddr, num::NonZeroUsize, sync::Arc, time::Duration};

use axum::{
    Router,
    body::{Body, Bytes},
    extract::ConnectInfo,
    http::{
        HeaderMap, Method, Request, StatusCode,
        header::{CACHE_CONTROL, CONTENT_TYPE, COOKIE, SET_COOKIE, VARY},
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
        ArticleConfig, EmailVerificationConfig, MediaConfig, RegistrationConfig, SessionConfig,
    },
    media::{MediaState, MediaStorage, process_next_media},
    state::AppState,
};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgPool};
use tempfile::TempDir;
use tower::ServiceExt;
use uuid::Uuid;

const CLIENT: &str = "198.51.100.7";
const PASSWORD: &str = "correct horse battery staple";
const UNLIMITED_REQUESTS: u32 = 1_000;
const CSRF_HEADER: &str = "x-csrf-token";
const VALIDITY: Duration = Duration::from_secs(3600);
const WAIT_STEP: Duration = Duration::from_millis(20);
const WAIT_ATTEMPTS: u32 = 250;
const PUBLIC_CACHE: &str = "public, max-age=60";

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
    let image = image::RgbImage::from_fn(width, height, |x, y| {
        image::Rgb([
            u8::try_from(x % 256).unwrap(),
            u8::try_from(y % 256).unwrap(),
            128,
        ])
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
    bytes: Bytes,
}

impl ApiResponse {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap()
    }

    fn error_code(&self) -> String {
        self.json()["error"]["code"].as_str().unwrap().to_owned()
    }

    fn cache_control(&self) -> &str {
        self.headers.get(CACHE_CONTROL).unwrap().to_str().unwrap()
    }

    fn assert_media(&self, expected: &[&String]) {
        let expected: Vec<String> = expected.iter().map(|id| (*id).clone()).collect();
        assert_eq!(self.media_ids(), expected);
    }

    fn media_ids(&self) -> Vec<String> {
        self.json()["media"]
            .as_array()
            .unwrap()
            .iter()
            .map(|media| media["id"].as_str().unwrap().to_owned())
            .collect()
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
    directory: TempDir,
}

impl TestApp {
    fn new(pool: PgPool) -> Self {
        let directory = TempDir::new().unwrap();
        let storage = MediaStorage::local(directory.path()).unwrap();
        let media = Arc::new(MediaState::new(storage, &MediaConfig::default()));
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
        .with_media(Arc::clone(&media));
        Self {
            router: build_router(state),
            pool,
            media,
            directory,
        }
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        session: Option<&Session>,
        csrf: bool,
        headers: &[(&str, &str)],
        body: Body,
    ) -> ApiResponse {
        let mut builder = Request::builder().method(method).uri(path);
        if let Some(session) = session {
            builder = builder.header(COOKIE, &session.cookie);
            if csrf {
                builder = builder.header(CSRF_HEADER, &session.csrf_token);
            }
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
        self.send(Method::GET, path, session, false, &[], Body::empty())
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
            true,
            &[("content-type", "application/json")],
            Body::from(confirm_licence(path, body).to_string()),
        )
        .await
    }

    async fn delete_media(&self, id: &str, session: &Session) -> ApiResponse {
        self.send(
            Method::DELETE,
            &format!("/api/v1/media/{id}"),
            Some(session),
            true,
            &[],
            Body::empty(),
        )
        .await
    }

    async fn upload(&self, session: &Session, data: &[u8]) -> String {
        let length = data.len().to_string();
        let response = self
            .send(
                Method::POST,
                "/api/v1/media",
                Some(session),
                true,
                &[("content-type", "image/png"), ("content-length", &length)],
                Body::from(data.to_vec()),
            )
            .await;
        assert_eq!(
            response.status,
            StatusCode::ACCEPTED,
            "{:?}",
            response.bytes
        );
        response.json()["media"]["id"].as_str().unwrap().to_owned()
    }

    async fn upload_ready(&self, session: &Session, data: &[u8]) -> String {
        let id = self.upload(session, data).await;
        self.process_all().await;
        id
    }

    async fn describe(&self, session: &Session, id: &str, attribution: &Value) {
        let response = self
            .send_json(
                Method::PATCH,
                &format!("/api/v1/media/{id}"),
                session,
                attribution,
            )
            .await;
        assert_eq!(response.status, StatusCode::OK, "{:?}", response.bytes);
    }

    async fn publish(&self, session: &Session, slug: &str, media: &[&str]) {
        for id in media {
            self.describe(session, id, &json!({ "license": "CC0-1.0" }))
                .await;
            let released = self
                .send(
                    Method::POST,
                    &format!("/api/v1/media/{id}/release"),
                    Some(session),
                    true,
                    &[],
                    Body::empty(),
                )
                .await;
            assert_eq!(released.status, StatusCode::OK, "{:?}", released.bytes);
        }
        let body = json!({
            "slug": slug,
            "language": "en",
            "summary": "Create article",
            "document": document_with_figures(media)
        });
        let created = self
            .send_json(Method::POST, "/api/v1/articles", session, &body)
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{:?}", created.bytes);
    }

    async fn create_draft(&self, session: &Session, media: &[&str]) -> ApiResponse {
        let body = json!({ "kind": "article", "document": document_with_figures(media) });
        self.send_json(Method::POST, "/api/v1/drafts", session, &body)
            .await
    }

    async fn process_all(&self) {
        while process_next_media(&self.pool, &self.media).await.unwrap() {}
    }

    async fn set_state(&self, id: &str, assignments: &str) {
        sqlx::query(AssertSqlSafe(format!(
            "UPDATE media SET {assignments} WHERE id = $1"
        )))
        .bind(Uuid::parse_str(id).unwrap())
        .execute(&self.pool)
        .await
        .unwrap();
    }

    async fn insert_uploading(&self, owner: &Session) -> String {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO media (id, owner_id, status, byte_size) VALUES ($1, $2, 'uploading', 0)",
        )
        .bind(id)
        .bind(owner.user_id.as_uuid())
        .execute(&self.pool)
        .await
        .unwrap();
        id.to_string()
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
            .send(
                Method::POST,
                "/api/v1/auth/login",
                None,
                false,
                &[(CONTENT_TYPE.as_str(), "application/json")],
                Body::from(body.to_string()),
            )
            .await;
        assert_eq!(response.status, StatusCode::OK);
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
            csrf_token: response.json()["csrf_token"].as_str().unwrap().to_owned(),
        }
    }

    async fn media_exists(&self, id: &str) -> bool {
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM media WHERE id = $1)")
            .bind(Uuid::parse_str(id).unwrap())
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    fn stored_blob_count(&self) -> usize {
        let mut count = 0;
        let mut pending = vec![self.directory.path().join("blobs")];
        while let Some(path) = pending.pop() {
            let Ok(entries) = std::fs::read_dir(&path) else {
                continue;
            };
            for entry in entries {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    count += 1;
                }
            }
        }
        count
    }
}

async fn lock_waiters(pool: &PgPool) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM pg_stat_activity
         WHERE datname = current_database() AND wait_event_type = 'Lock'",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn wait_for_lock_waiter(pool: &PgPool) {
    for _ in 0..WAIT_ATTEMPTS {
        if lock_waiters(pool).await >= 1 {
            return;
        }
        tokio::time::sleep(WAIT_STEP).await;
    }
    panic!("no request waited for the lock");
}

struct OwnMedia {
    uploading: String,
    pending: String,
    processing: String,
    ready: String,
    failed: String,
    removed: String,
    public: String,
}

async fn media_in_every_state(app: &TestApp, owner: &Session) -> OwnMedia {
    let uploading = app.insert_uploading(owner).await;
    let ready = app.upload_ready(owner, &png(16, 16)).await;
    let public = app.upload_ready(owner, &png(18, 18)).await;
    app.publish(owner, "rhemon", &[&public]).await;
    let failed = app.upload_ready(owner, &png(20, 20)).await;
    app.set_state(&failed, "status = 'failed', failure = 'invalid_image'")
        .await;
    let removed = app.upload_ready(owner, &png(22, 22)).await;
    app.set_state(
        &removed,
        "status = 'removed', removed_at = now(), removal_reason = 'other'",
    )
    .await;
    let processing = app.upload(owner, &png(24, 24)).await;
    app.set_state(&processing, "status = 'processing', attempts = 1")
        .await;
    let pending = app.upload(owner, &png(26, 26)).await;
    OwnMedia {
        uploading,
        pending,
        processing,
        ready,
        failed,
        removed,
        public,
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_own_media_in_every_state_privately(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let bob = app.sign_in("bob").await;
    let foreign = app.upload_ready(&bob, &png(30, 30)).await;
    let own = media_in_every_state(&app, &jane).await;

    let anonymous = app.get("/api/v1/account/media", None).await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    assert_eq!(anonymous.cache_control(), "no-store");

    let listed = app.get("/api/v1/account/media", Some(&jane)).await;
    assert_eq!(listed.status, StatusCode::OK);
    assert_eq!(listed.cache_control(), "no-store");
    listed.assert_media(&[
        &own.pending,
        &own.processing,
        &own.removed,
        &own.failed,
        &own.public,
        &own.ready,
        &own.uploading,
    ]);
    assert_eq!(listed.json()["next_cursor"], Value::Null);
    let body = listed.json();
    let entries = body["media"].as_array().unwrap();
    for entry in entries {
        assert!(entry.get("sha256").is_none());
        assert!(entry.get("owner_id").is_none());
    }
    let statuses: Vec<&str> = entries
        .iter()
        .map(|entry| entry["status"].as_str().unwrap())
        .collect();
    assert_eq!(
        statuses,
        [
            "pending",
            "processing",
            "removed",
            "failed",
            "ready",
            "ready",
            "uploading"
        ]
    );
    let ready = &entries[5];
    assert_eq!(ready["visibility"], "unpublished");
    assert_eq!(ready["width"], 16);
    assert_eq!(ready["height"], 16);
    assert_eq!(ready["content_type"], "image/png");
    assert_eq!(
        ready["variants"][0]["url"],
        format!("/api/v1/media/{}/variants/small", own.ready)
    );
    assert_eq!(entries[3]["failure"], "invalid_image");
    assert_eq!(entries[3]["variants"], json!([]));
    assert_eq!(entries[4]["visibility"], "public");
    assert!(entries[4]["published_at"].is_string());

    let bobs = app.get("/api/v1/account/media", Some(&bob)).await;
    bobs.assert_media(&[&foreign]);
}

#[sqlx::test(migrations = "../migrations")]
async fn filters_and_paginates_own_media(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let own = media_in_every_state(&app, &jane).await;
    app.describe(
        &jane,
        &own.ready,
        &json!({ "description": "Mount Everest at dawn", "creator": "Ada Lovelace" }),
    )
    .await;

    let mut collected = Vec::new();
    let mut path = "/api/v1/account/media?limit=3".to_owned();
    loop {
        let page = app.get(&path, Some(&jane)).await;
        assert_eq!(page.status, StatusCode::OK);
        let ids = page.media_ids();
        assert!(ids.len() <= 3);
        collected.extend(ids);
        match page.json()["next_cursor"].as_str() {
            Some(cursor) => path = format!("/api/v1/account/media?limit=3&cursor={cursor}"),
            None => break,
        }
    }
    let all = app.get("/api/v1/account/media", Some(&jane)).await;
    assert_eq!(collected, all.media_ids());

    for (query, expected) in [
        ("status=ready", vec![&own.public, &own.ready]),
        ("status=failed", vec![&own.failed]),
        ("status=uploading", vec![&own.uploading]),
        ("visibility=public", vec![&own.public]),
        ("status=ready&visibility=unpublished", vec![&own.ready]),
        ("q=everest", vec![&own.ready]),
        ("q=LOVE", vec![&own.ready]),
        ("q=everest%20dusk", vec![]),
        ("q=%26%7C%21", vec![]),
    ] {
        let filtered = app
            .get(&format!("/api/v1/account/media?{query}"), Some(&jane))
            .await;
        assert_eq!(filtered.status, StatusCode::OK, "{query}");
        filtered.assert_media(&expected);
    }

    for (query, code) in [
        ("status=deleted", "invalid_status"),
        ("visibility=private", "invalid_visibility"),
        ("cursor=nonsense", "invalid_cursor"),
        ("limit=0", "invalid_limit"),
        ("limit=101", "invalid_limit"),
    ] {
        let rejected = app
            .get(&format!("/api/v1/account/media?{query}"), Some(&jane))
            .await;
        assert_eq!(rejected.status, StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(rejected.error_code(), code);
        assert_eq!(rejected.cache_control(), "no-store");
    }
    let long = app
        .get(
            &format!("/api/v1/account/media?q={}", "a".repeat(101)),
            Some(&jane),
        )
        .await;
    assert_eq!(long.error_code(), "invalid_search");
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_only_public_ready_media_publicly(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let bob = app.sign_in("bob").await;
    let first = app.upload_ready(&bob, &png(32, 32)).await;
    let second = app.upload_ready(&bob, &png(34, 34)).await;
    app.describe(
        &bob,
        &first,
        &json!({ "description": "Harbour of Hamburg", "creator": "Grace Hopper" }),
    )
    .await;
    app.describe(
        &bob,
        &second,
        &json!({ "description": "Lighthouse in fog", "creator": "Grace Hopper" }),
    )
    .await;
    app.publish(&bob, "harbour", &[&first, &second]).await;
    let private = app.upload_ready(&bob, &png(36, 36)).await;
    let own = media_in_every_state(&app, &jane).await;

    let listed = app.get("/api/v1/media", Some(&bob)).await;
    assert_eq!(listed.status, StatusCode::OK);
    assert_eq!(listed.cache_control(), PUBLIC_CACHE);
    assert!(listed.headers.get(VARY).is_none());
    let ids = listed.media_ids();
    assert_eq!(ids.len(), 3);
    for expected in [&first, &second, &own.public] {
        assert!(ids.contains(expected));
    }
    for hidden in [
        &own.ready,
        &own.removed,
        &own.failed,
        &own.pending,
        &own.processing,
        &own.uploading,
        &private,
    ] {
        assert!(!ids.contains(hidden));
    }
    for entry in listed.json()["media"].as_array().unwrap() {
        assert!(entry.get("sha256").is_none());
        assert_eq!(entry["status"], "ready");
        assert_eq!(entry["visibility"], "public");
    }

    let mut collected = Vec::new();
    let mut path = "/api/v1/media?limit=1".to_owned();
    loop {
        let page = app.get(&path, None).await;
        assert_eq!(page.status, StatusCode::OK);
        collected.extend(page.media_ids());
        match page.json()["next_cursor"].as_str() {
            Some(cursor) => path = format!("/api/v1/media?limit=1&cursor={cursor}"),
            None => break,
        }
    }
    assert_eq!(collected, ids);

    let hopper = app.get("/api/v1/media?q=grace%20hop", None).await;
    assert_eq!(hopper.media_ids().len(), 2);
    let fog = app.get("/api/v1/media?q=FOG", None).await;
    fog.assert_media(&[&second]);
    let paged = app.get("/api/v1/media?q=hopper&limit=1", None).await;
    let cursor = paged.json()["next_cursor"].as_str().unwrap().to_owned();
    let rest = app
        .get(
            &format!("/api/v1/media?q=hopper&limit=1&cursor={cursor}"),
            None,
        )
        .await;
    assert_eq!(rest.media_ids().len(), 1);
    assert_ne!(rest.media_ids(), paged.media_ids());
    assert_eq!(rest.json()["next_cursor"], Value::Null);
    let punctuation = app.get("/api/v1/media?q=%3A*%20%26", None).await;
    assert_eq!(punctuation.media_ids(), Vec::<String>::new());

    app.set_state(
        &first,
        "status = 'removed', removed_at = now(), removal_reason = 'copyright'",
    )
    .await;
    let after_removal = app.get("/api/v1/media", None).await;
    assert!(!after_removal.media_ids().contains(&first));

    for (query, code) in [
        ("cursor=nonsense", "invalid_cursor"),
        ("limit=abc", "invalid_limit"),
    ] {
        let rejected = app.get(&format!("/api/v1/media?{query}"), None).await;
        assert_eq!(rejected.status, StatusCode::BAD_REQUEST);
        assert_eq!(rejected.error_code(), code);
        assert_eq!(rejected.cache_control(), "no-store");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn resolves_media_in_batches_without_revealing_private_media(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let bob = app.sign_in("bob").await;
    let foreign_private = app.upload_ready(&bob, &png(40, 40)).await;
    let foreign_public = app.upload_ready(&bob, &png(42, 42)).await;
    app.publish(&bob, "foreign", &[&foreign_public]).await;
    let removed_public = app.upload_ready(&bob, &png(44, 44)).await;
    app.publish(&bob, "removed", &[&removed_public]).await;
    app.set_state(
        &removed_public,
        "status = 'removed', removed_at = now(), removal_reason = 'privacy'",
    )
    .await;
    let own = media_in_every_state(&app, &jane).await;
    let unknown = Uuid::now_v7().to_string();
    let requested = [
        &own.public,
        &own.ready,
        &foreign_private,
        &unknown,
        &removed_public,
        &own.failed,
        &own.removed,
        &own.pending,
        &foreign_public,
        &own.public,
    ];
    let list = requested
        .iter()
        .map(|id| id.as_str())
        .collect::<Vec<_>>()
        .join(",");

    let public = app
        .get(&format!("/api/v1/media/resolve?ids={list}"), Some(&jane))
        .await;
    assert_eq!(public.status, StatusCode::OK);
    assert_eq!(public.cache_control(), PUBLIC_CACHE);
    assert!(public.headers.get(VARY).is_none());
    let anonymous = app
        .get(&format!("/api/v1/media/resolve?ids={list}"), None)
        .await;
    assert_eq!(anonymous.bytes, public.bytes);
    let entries = public.json()["media"].as_array().unwrap().clone();
    let summary: Vec<(String, String)> = entries
        .iter()
        .map(|entry| {
            (
                entry["id"].as_str().unwrap().to_owned(),
                entry["status"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let expected = |pairs: &[(&String, &str)]| -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(id, status)| ((*id).clone(), (*status).to_owned()))
            .collect()
    };
    assert_eq!(
        summary,
        expected(&[
            (&own.public, "available"),
            (&own.ready, "missing"),
            (&foreign_private, "missing"),
            (&unknown, "missing"),
            (&removed_public, "removed"),
            (&own.failed, "missing"),
            (&own.removed, "missing"),
            (&own.pending, "missing"),
            (&foreign_public, "available"),
        ])
    );
    let available = &entries[0]["media"];
    assert_eq!(available["width"], 18);
    assert_eq!(available["height"], 18);
    assert!(available.get("sha256").is_none());
    assert!(!available["variants"].as_array().unwrap().is_empty());
    for entry in &entries[1..8] {
        assert!(entry.get("media").is_none());
    }

    let private = app
        .get(
            &format!("/api/v1/account/media/resolve?ids={list}"),
            Some(&jane),
        )
        .await;
    assert_eq!(private.status, StatusCode::OK);
    assert_eq!(private.cache_control(), "no-store");
    let statuses: Vec<String> = private.json()["media"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["status"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        statuses,
        [
            "available",
            "available",
            "missing",
            "missing",
            "removed",
            "available",
            "removed",
            "available",
            "available"
        ]
    );
    assert_eq!(private.json()["media"][5]["media"]["status"], "failed");
    assert_eq!(private.json()["media"][7]["media"]["status"], "pending");
    let unauthenticated = app
        .get(&format!("/api/v1/account/media/resolve?ids={list}"), None)
        .await;
    assert_eq!(unauthenticated.status, StatusCode::UNAUTHORIZED);
    assert_eq!(unauthenticated.cache_control(), "no-store");

    let hundred: Vec<String> = (0..100).map(|_| Uuid::now_v7().to_string()).collect();
    let at_limit = app
        .get(
            &format!("/api/v1/media/resolve?ids={}", hundred.join(",")),
            None,
        )
        .await;
    assert_eq!(at_limit.status, StatusCode::OK);
    assert_eq!(at_limit.media_ids().len(), 100);
    let over_limit = format!("{},{}", hundred.join(","), Uuid::now_v7());
    for path in [
        format!("/api/v1/media/resolve?ids={over_limit}"),
        format!("/api/v1/media/resolve?ids={},not-an-id", own.public),
        "/api/v1/media/resolve?ids=".to_owned(),
        "/api/v1/media/resolve".to_owned(),
    ] {
        let rejected = app.get(&path, None).await;
        assert_eq!(rejected.status, StatusCode::BAD_REQUEST, "{path}");
        assert_eq!(rejected.error_code(), "invalid_media_ids");
        assert_eq!(rejected.cache_control(), "no-store");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn deletes_only_own_unpublished_unreferenced_media(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let bob = app.sign_in("bob").await;
    let own = media_in_every_state(&app, &jane).await;
    let blobs_before = app.stored_blob_count();

    let without_token = app
        .send(
            Method::DELETE,
            &format!("/api/v1/media/{}", own.ready),
            Some(&jane),
            false,
            &[],
            Body::empty(),
        )
        .await;
    assert_eq!(without_token.status, StatusCode::FORBIDDEN);
    assert!(app.media_exists(&own.ready).await);

    let foreign = app.delete_media(&own.ready, &bob).await;
    assert_eq!(foreign.status, StatusCode::NOT_FOUND);
    assert_eq!(foreign.cache_control(), "no-store");
    let unknown = app.delete_media(&Uuid::now_v7().to_string(), &jane).await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    assert_eq!(unknown.bytes, foreign.bytes);

    for (id, status, code) in [
        (&own.public, StatusCode::CONFLICT, "media_published"),
        (&own.removed, StatusCode::GONE, "media_removed"),
        (&own.pending, StatusCode::CONFLICT, "media_processing"),
        (&own.processing, StatusCode::CONFLICT, "media_processing"),
        (&own.uploading, StatusCode::CONFLICT, "media_processing"),
    ] {
        let rejected = app.delete_media(id, &jane).await;
        assert_eq!(rejected.status, status, "{code}");
        assert_eq!(rejected.error_code(), code);
        assert!(app.media_exists(id).await);
    }

    let draft = app.create_draft(&jane, &[&own.ready]).await;
    assert_eq!(draft.status, StatusCode::CREATED, "{:?}", draft.bytes);
    let draft_id = draft.json()["draft"]["id"].as_str().unwrap().to_owned();
    let in_use = app.delete_media(&own.ready, &jane).await;
    assert_eq!(in_use.status, StatusCode::CONFLICT);
    assert_eq!(in_use.error_code(), "media_in_use");
    assert_eq!(
        in_use.json()["error"]["details"]["draft_ids"],
        json!([draft_id])
    );
    let discarded = app
        .send(
            Method::DELETE,
            &format!("/api/v1/drafts/{draft_id}?version=1"),
            Some(&jane),
            true,
            &[],
            Body::empty(),
        )
        .await;
    assert_eq!(discarded.status, StatusCode::NO_CONTENT);

    for id in [&own.ready, &own.failed] {
        let deleted = app.delete_media(id, &jane).await;
        assert_eq!(deleted.status, StatusCode::NO_CONTENT);
        assert_eq!(deleted.cache_control(), "no-store");
        assert!(!app.media_exists(id).await);
        let shown = app.get(&format!("/api/v1/media/{id}"), Some(&jane)).await;
        assert_eq!(shown.status, StatusCode::NOT_FOUND);
        let again = app.delete_media(id, &jane).await;
        assert_eq!(again.status, StatusCode::NOT_FOUND);
    }
    let variants: i64 =
        sqlx::query_scalar("SELECT count(*) FROM media_variants WHERE media_id = $1")
            .bind(Uuid::parse_str(&own.ready).unwrap())
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(variants, 0);
    assert_eq!(app.stored_blob_count(), blobs_before);
    let listed = app.get("/api/v1/account/media", Some(&jane)).await;
    assert!(!listed.media_ids().contains(&own.ready));

    let reference = app.create_draft(&jane, &[&own.ready]).await;
    assert_eq!(reference.status, StatusCode::BAD_REQUEST);
    assert_eq!(reference.error_code(), "unavailable_media");
}

#[sqlx::test(migrations = "../migrations")]
async fn frees_the_quota_of_deleted_media(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let id = app.upload_ready(&jane, &png(16, 16)).await;
    let duplicate = app.upload_ready(&jane, &png(16, 16)).await;
    let usage = || async {
        sqlx::query_as::<_, (i64, i64)>(
            "SELECT count(*), COALESCE(sum(byte_size), 0)::int8 FROM media WHERE owner_id = $1",
        )
        .bind(jane.user_id.as_uuid())
        .fetch_one(&app.pool)
        .await
        .unwrap()
    };
    let (items, bytes) = usage().await;
    assert_eq!(items, 2);

    let deleted = app.delete_media(&id, &jane).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    let (items_after, bytes_after) = usage().await;
    assert_eq!(items_after, 1);
    assert_eq!(bytes_after * 2, bytes);
    let shared = app
        .get(
            &format!("/api/v1/media/{duplicate}/variants/small"),
            Some(&jane),
        )
        .await;
    assert_eq!(shared.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn sees_draft_references_committed_while_waiting(pool: PgPool) {
    let app = Arc::new(TestApp::new(pool));
    let jane = Arc::new(app.sign_in("jane").await);
    let id = app.upload_ready(&jane, &png(16, 16)).await;
    let draft = app.create_draft(&jane, &[]).await;
    let draft_id = Uuid::parse_str(draft.json()["draft"]["id"].as_str().unwrap()).unwrap();

    let mut reference = app.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM media WHERE id = $1 FOR KEY SHARE")
        .bind(Uuid::parse_str(&id).unwrap())
        .execute(&mut *reference)
        .await
        .unwrap();
    sqlx::query("INSERT INTO document_draft_media (draft_id, media_id) VALUES ($1, $2)")
        .bind(draft_id)
        .bind(Uuid::parse_str(&id).unwrap())
        .execute(&mut *reference)
        .await
        .unwrap();
    let deletion = {
        let (app, jane, id) = (Arc::clone(&app), Arc::clone(&jane), id.clone());
        tokio::spawn(async move { app.delete_media(&id, &jane).await })
    };
    wait_for_lock_waiter(&app.pool).await;
    reference.commit().await.unwrap();
    let deletion = deletion.await.unwrap();

    assert_eq!(deletion.status, StatusCode::CONFLICT);
    assert_eq!(deletion.error_code(), "media_in_use");
    assert!(app.media_exists(&id).await);
}

#[sqlx::test(migrations = "../migrations")]
async fn sees_publications_committed_while_waiting(pool: PgPool) {
    let app = Arc::new(TestApp::new(pool));
    let jane = Arc::new(app.sign_in("jane").await);
    let id = app.upload_ready(&jane, &png(16, 16)).await;

    let mut publication = app.pool.begin().await.unwrap();
    sqlx::query(
        "UPDATE media
         SET license = 'CC0-1.0', released_at = now(), visibility = 'public', published_at = now()
         WHERE id = $1",
    )
    .bind(Uuid::parse_str(&id).unwrap())
    .execute(&mut *publication)
    .await
    .unwrap();
    let deletion = {
        let (app, jane, id) = (Arc::clone(&app), Arc::clone(&jane), id.clone());
        tokio::spawn(async move { app.delete_media(&id, &jane).await })
    };
    wait_for_lock_waiter(&app.pool).await;
    publication.commit().await.unwrap();
    let deletion = deletion.await.unwrap();

    assert_eq!(deletion.status, StatusCode::CONFLICT);
    assert_eq!(deletion.error_code(), "media_published");
    assert!(app.media_exists(&id).await);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_draft_references_to_media_deleted_while_waiting(pool: PgPool) {
    let app = Arc::new(TestApp::new(pool));
    let jane = Arc::new(app.sign_in("jane").await);
    let id = app.upload_ready(&jane, &png(16, 16)).await;

    let mut deletion = app.pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM media WHERE id = $1 FOR UPDATE")
        .bind(Uuid::parse_str(&id).unwrap())
        .execute(&mut *deletion)
        .await
        .unwrap();
    sqlx::query("DELETE FROM media WHERE id = $1")
        .bind(Uuid::parse_str(&id).unwrap())
        .execute(&mut *deletion)
        .await
        .unwrap();
    let draft = {
        let (app, jane, id) = (Arc::clone(&app), Arc::clone(&jane), id.clone());
        tokio::spawn(async move { app.create_draft(&jane, &[&id]).await })
    };
    wait_for_lock_waiter(&app.pool).await;
    deletion.commit().await.unwrap();
    let draft = draft.await.unwrap();

    assert_eq!(draft.status, StatusCode::BAD_REQUEST, "{:?}", draft.bytes);
    assert_eq!(draft.error_code(), "unavailable_media");
}
