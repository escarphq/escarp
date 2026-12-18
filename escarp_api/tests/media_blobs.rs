// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{
    collections::BTreeSet,
    convert::Infallible,
    io::Cursor,
    net::SocketAddr,
    path::{Path, PathBuf},
    pin::Pin,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    body::{Body, Bytes, HttpBody},
    extract::ConnectInfo,
    http::{Method, Request, Response, StatusCode, request::Parts},
};
use escarp_api::{
    accounts::IdentityId,
    app::build_router,
    client_ip::TrustedProxies,
    config::{
        ArticleConfig, EmailVerificationConfig, MediaConfig, RegistrationConfig, S3StorageConfig,
        SessionConfig,
    },
    database,
    media::{
        BlobDeletions, ImageFormat, MediaId, MediaState, MediaStorage, delete_retired_blobs,
        process_next_media, retire_unreferenced_blobs, upload_media,
    },
    state::AppState,
};
use futures_util::future::join_all;
use http_body_util::BodyExt;
use hyper_util::{
    rt::{TokioExecutor, TokioIo},
    server::conn::auto::Builder as ConnectionBuilder,
    service::TowerToHyperService,
};
use s3s::{
    auth::SimpleAuth,
    service::{S3Service, S3ServiceBuilder},
};
use s3s_fs::FileSystem;
use sha2::{Digest, Sha256};
use sqlx::{
    PgPool,
    error::BoxDynError,
    migrate::{MigrateError, Migration, MigrationSource, Migrator},
};
use tempfile::TempDir;
use tokio::{net::TcpListener, sync::Notify, task::JoinHandle};
use tower::ServiceExt;
use uuid::Uuid;

const CLIENT: &str = "198.51.100.7";
const S3_BUCKET: &str = "escarp-media";
const S3_ACCESS_KEY: &str = "escarp-test";
const S3_SECRET_KEY: &str = "escarp-test-secret";
const WAIT_STEP: Duration = Duration::from_millis(20);
const WAIT_ATTEMPTS: u32 = 500;
const BLOB_GENERATIONS_MIGRATION: i64 = 20261218270000;
const LEGACY_GENERATION: Uuid = Uuid::nil();
const CHECK_VIOLATION: &str = "23514";
const NOT_NULL_VIOLATION: &str = "23502";
const RESTRICT_VIOLATION: &str = "23001";
const UNDEFINED_COLUMN: &str = "42703";
const UNIQUE_VIOLATION: &str = "23505";

type BlobKey = (Vec<u8>, Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operation {
    Put,
    Delete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    Deny,
    DenyThenApply,
    Pause,
}

struct FaultRule {
    operation: Operation,
    key: String,
    fault: Fault,
}

#[derive(Default)]
struct Faults {
    rules: Mutex<Vec<FaultRule>>,
    late: Mutex<Vec<(Parts, Bytes)>>,
    paused: Mutex<usize>,
    resume: Notify,
}

impl Faults {
    fn set(&self, operation: Operation, key: &str, fault: Fault) {
        self.rules.lock().unwrap().push(FaultRule {
            operation,
            key: key.to_owned(),
            fault,
        });
    }

    fn clear(&self) {
        self.rules.lock().unwrap().clear();
    }

    fn matching(&self, parts: &Parts, body: &[u8]) -> Option<Fault> {
        let path = parts.uri.path().to_owned();
        let (operation, keys) = if parts.method == Method::PUT {
            (Operation::Put, path)
        } else if parts.method == Method::DELETE {
            (Operation::Delete, path)
        } else if parts.method == Method::POST {
            (
                Operation::Delete,
                String::from_utf8_lossy(body).into_owned(),
            )
        } else {
            return None;
        };
        self.rules
            .lock()
            .unwrap()
            .iter()
            .find(|rule| rule.operation == operation && keys.contains(&rule.key))
            .map(|rule| rule.fault)
    }

    fn paused(&self) -> usize {
        *self.paused.lock().unwrap()
    }
}

#[derive(Clone)]
struct S3Gateway {
    service: S3Service,
    faults: Arc<Faults>,
}

impl S3Gateway {
    async fn forward(&self, parts: Parts, body: Bytes) -> Response<s3s::Body> {
        self.service
            .call(Request::from_parts(parts, s3s::Body::from(body)))
            .await
            .unwrap()
    }

    async fn respond<B>(self, request: Request<B>) -> Response<s3s::Body>
    where
        B: HttpBody<Data = Bytes>,
        B::Error: std::fmt::Debug,
    {
        let (parts, body) = request.into_parts();
        let body = body.collect().await.unwrap().to_bytes();
        match self.faults.matching(&parts, &body) {
            None => self.forward(parts, body).await,
            Some(Fault::Deny) => denied(),
            Some(Fault::DenyThenApply) => {
                self.faults.late.lock().unwrap().push((parts, body));
                denied()
            }
            Some(Fault::Pause) => {
                let mut resumed = std::pin::pin!(self.faults.resume.notified());
                resumed.as_mut().enable();
                *self.faults.paused.lock().unwrap() += 1;
                resumed.await;
                self.forward(parts, body).await
            }
        }
    }

    async fn apply_late_requests(&self) -> usize {
        let late = std::mem::take(&mut *self.faults.late.lock().unwrap());
        let count = late.len();
        for (parts, body) in late {
            let response = self.forward(parts, body).await;
            assert!(response.status().is_success(), "{}", response.status());
        }
        count
    }
}

fn denied() -> Response<s3s::Body> {
    Response::builder()
        .status(StatusCode::FORBIDDEN)
        .body(s3s::Body::from(
            "<Error><Code>AccessDenied</Code></Error>".to_owned(),
        ))
        .unwrap()
}

struct Backend {
    storage: MediaStorage,
    root: PathBuf,
    gateway: Option<S3Gateway>,
    _directory: TempDir,
}

impl Backend {
    fn local() -> Self {
        let directory = TempDir::new().unwrap();
        Self {
            storage: MediaStorage::local(directory.path()).unwrap(),
            root: directory.path().to_path_buf(),
            gateway: None,
            _directory: directory,
        }
    }

    async fn s3() -> Self {
        let directory = TempDir::new().unwrap();
        let root = directory.path().join(S3_BUCKET);
        std::fs::create_dir(&root).unwrap();
        let mut builder = S3ServiceBuilder::new(FileSystem::new(directory.path()).unwrap());
        builder.set_auth(SimpleAuth::from_single(S3_ACCESS_KEY, S3_SECRET_KEY));
        let gateway = S3Gateway {
            service: builder.build(),
            faults: Arc::default(),
        };
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let served = gateway.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let gateway = served.clone();
                tokio::spawn(async move {
                    let service = tower::service_fn(move |request| {
                        let gateway = gateway.clone();
                        async move { Ok::<_, Infallible>(gateway.respond(request).await) }
                    });
                    let _ = ConnectionBuilder::new(TokioExecutor::new())
                        .serve_connection(TokioIo::new(stream), TowerToHyperService::new(service))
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
        Self {
            storage,
            root,
            gateway: Some(gateway),
            _directory: directory,
        }
    }

    fn gateway(&self) -> &S3Gateway {
        self.gateway.as_ref().unwrap()
    }

    fn faults(&self) -> &Faults {
        &self.gateway().faults
    }
}

struct TestMedia {
    pool: PgPool,
    media: Arc<MediaState>,
    backend: Backend,
    owner: IdentityId,
}

impl TestMedia {
    async fn new(pool: PgPool, backend: Backend) -> Self {
        let owner = insert_owner(&pool).await;
        let media = Arc::new(MediaState::new(
            backend.storage.clone(),
            &MediaConfig::default(),
        ));
        Self {
            pool,
            media,
            backend,
            owner,
        }
    }

    async fn upload(&self, data: &[u8]) -> MediaId {
        upload_media(
            &self.pool,
            &self.media,
            self.owner,
            ImageFormat::Png,
            Some(data.len() as u64),
            Body::from(data.to_vec()),
        )
        .await
        .unwrap()
        .id
    }

    async fn process_next(&self) {
        assert!(process_next_media(&self.pool, &self.media).await.unwrap());
    }

    async fn upload_ready(&self, data: &[u8]) -> MediaId {
        let id = self.upload(data).await;
        self.process_next().await;
        assert_eq!(self.status(id).await, "ready");
        id
    }

    fn spawn_processing(&self) -> JoinHandle<bool> {
        let (pool, media) = (self.pool.clone(), Arc::clone(&self.media));
        tokio::spawn(async move { process_next_media(&pool, &media).await.unwrap() })
    }

    async fn status(&self, id: MediaId) -> String {
        sqlx::query_scalar("SELECT status FROM media WHERE id = $1")
            .bind(id)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn execute_for(&self, statement: &'static str, id: MediaId) {
        sqlx::query(statement)
            .bind(id)
            .execute(&self.pool)
            .await
            .unwrap();
    }

    async fn execute(&self, statement: &'static str) {
        sqlx::query(statement).execute(&self.pool).await.unwrap();
    }

    async fn delete(&self, id: MediaId) {
        self.execute_for("DELETE FROM media WHERE id = $1", id)
            .await;
    }

    async fn make_available(&self, id: MediaId) {
        self.execute_for("UPDATE media SET available_at = now() WHERE id = $1", id)
            .await;
    }

    async fn age_blobs(&self) {
        self.execute("UPDATE media_blobs SET registered_at = now() - interval '2 days'")
            .await;
    }

    async fn end_waiting(&self) {
        self.execute("UPDATE media_blob_deletions SET next_attempt_at = now()")
            .await;
    }

    async fn retire(&self) -> u64 {
        self.age_blobs().await;
        retire_unreferenced_blobs(&self.pool).await.unwrap()
    }

    async fn delete_retired(&self) -> BlobDeletions {
        delete_retired_blobs(&self.pool, &self.media).await.unwrap()
    }

    fn spawn_deletion(&self) -> JoinHandle<BlobDeletions> {
        let (pool, media) = (self.pool.clone(), Arc::clone(&self.media));
        tokio::spawn(async move { delete_retired_blobs(&pool, &media).await.unwrap() })
    }

    async fn keys(&self) -> Vec<BlobKey> {
        sqlx::query_as("SELECT sha256, generation FROM media_blobs ORDER BY sha256")
            .fetch_all(&self.pool)
            .await
            .unwrap()
    }

    async fn keys_of(&self, id: MediaId) -> Vec<BlobKey> {
        sqlx::query_as(
            "SELECT sha256, generation FROM media_blobs
             WHERE sha256 IN (
                 SELECT sha256 FROM media WHERE id = $1
                 UNION
                 SELECT sha256 FROM media_variants WHERE media_id = $1
             )
             ORDER BY sha256",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }

    async fn queued(&self) -> Vec<(Vec<u8>, Uuid, i32)> {
        sqlx::query_as(
            "SELECT sha256, generation, attempts FROM media_blob_deletions
             ORDER BY sha256, generation",
        )
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }

    async fn queued_failures(&self) -> Vec<Option<String>> {
        sqlx::query_scalar("SELECT last_failure FROM media_blob_deletions")
            .fetch_all(&self.pool)
            .await
            .unwrap()
    }

    async fn queue_deletion(&self, checksum: &[u8], generation: Uuid, minutes_overdue: i32) {
        sqlx::query(
            "INSERT INTO media_blob_deletions (sha256, generation, byte_size, next_attempt_at)
             VALUES ($1, $2, 10, now() - make_interval(mins => $3))",
        )
        .bind(checksum)
        .bind(generation)
        .bind(minutes_overdue)
        .execute(&self.pool)
        .await
        .unwrap();
    }

    async fn media_contents(&self) -> Vec<(Uuid, Option<Vec<u8>>, i64, i32, Option<Vec<u8>>)> {
        sqlx::query_as(
            "SELECT id, media.sha256, media.byte_size, attempts, media_variants.sha256
             FROM media
             LEFT JOIN media_variants ON media_id = id
             ORDER BY id",
        )
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }

    async fn lock_waiters(&self) -> i64 {
        sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity
             WHERE datname = current_database() AND wait_event_type = 'Lock'",
        )
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }

    async fn assert_served(&self, id: MediaId) {
        assert_eq!(self.variant(id).await.0, StatusCode::OK);
    }

    async fn variant(&self, id: MediaId) -> (StatusCode, Bytes) {
        self.execute_for(
            "UPDATE media
             SET visibility = 'public', license = 'CC0-1.0', released_at = now(),
                 published_at = now()
             WHERE id = $1 AND visibility = 'unpublished'",
            id,
        )
        .await;
        let state = AppState::new(
            self.pool.clone(),
            &RegistrationConfig::default(),
            &EmailVerificationConfig::default(),
            &SessionConfig::default(),
            &ArticleConfig::default(),
            TrustedProxies::default(),
            None,
        )
        .with_media(Arc::clone(&self.media));
        let mut request = Request::builder()
            .uri(format!("/api/v1/media/{id}/variants/small"))
            .body(Body::empty())
            .unwrap();
        let peer = SocketAddr::new(CLIENT.parse().unwrap(), 50_000);
        request.extensions_mut().insert(ConnectInfo(peer));
        let response = build_router(state).oneshot(request).await.unwrap();
        let status = response.status();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        (status, body)
    }

    fn file(&self, (checksum, generation): &BlobKey) -> PathBuf {
        let hex: String = checksum.iter().map(|byte| format!("{byte:02x}")).collect();
        let name = if *generation == LEGACY_GENERATION {
            hex.clone()
        } else {
            format!("{hex}-{generation}")
        };
        self.backend.root.join("blobs").join(&hex[..2]).join(name)
    }

    fn files_exist(&self, keys: &[BlobKey]) -> Vec<bool> {
        keys.iter().map(|key| self.file(key).exists()).collect()
    }
}

async fn insert_owner(pool: &PgPool) -> IdentityId {
    let id = IdentityId::generate();
    sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, 'bot', 'jane')")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    id
}

fn sha256(data: &[u8]) -> Vec<u8> {
    Sha256::digest(data).to_vec()
}

fn legacy_key(data: &[u8]) -> BlobKey {
    (sha256(data), LEGACY_GENERATION)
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

async fn wait_for_paused_requests(faults: &Faults, count: usize) {
    wait_until(|| async { faults.paused() == count }).await;
}

fn database_code(error: &sqlx::Error) -> String {
    let code = error.as_database_error().unwrap().code();
    code.unwrap().into_owned()
}

fn generations(keys: &[BlobKey]) -> BTreeSet<Uuid> {
    keys.iter().map(|(_, generation)| *generation).collect()
}

async fn assert_reuploads_use_new_generations(app: &TestMedia) {
    let image = png(16, 16);
    let first = app.upload_ready(&image).await;
    let retired = app.keys_of(first).await;
    app.delete(first).await;
    assert_eq!(app.retire().await, 2);

    let second = app.upload_ready(&image).await;
    let current = app.keys_of(second).await;

    assert_eq!(current.len(), 2);
    assert!(generations(&current).is_disjoint(&generations(&retired)));
    assert_eq!(app.files_exist(&retired), [true, true]);
    assert_eq!(app.delete_retired().await, BlobDeletions::default());
    app.end_waiting().await;
    let deletions = app.delete_retired().await;
    assert_eq!((deletions.deleted, deletions.failed), (2, 0));
    assert!(deletions.freed_bytes > 0);
    assert_eq!(app.files_exist(&retired), [false, false]);
    assert_eq!(app.files_exist(&current), [true, true]);
    assert!(app.queued().await.is_empty());
    app.assert_served(second).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn reuploads_use_new_generations_with_local_storage(pool: PgPool) {
    assert_reuploads_use_new_generations(&TestMedia::new(pool, Backend::local()).await).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn reuploads_use_new_generations_with_s3_storage(pool: PgPool) {
    assert_reuploads_use_new_generations(&TestMedia::new(pool, Backend::s3().await).await).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn late_deletions_never_reach_active_generations(pool: PgPool) {
    let app = TestMedia::new(pool, Backend::s3().await).await;
    let faults = app.backend.faults();
    let image = png(16, 16);
    let first = app.upload_ready(&image).await;
    let retired = app.keys_of(first).await;
    app.delete(first).await;
    app.retire().await;
    app.end_waiting().await;
    faults.set(Operation::Delete, "blobs/", Fault::DenyThenApply);
    let failed = app.delete_retired().await;
    assert_eq!((failed.deleted, failed.failed), (0, 2));
    assert_eq!(app.files_exist(&retired), [true, true]);

    faults.clear();
    let second = app.upload_ready(&image).await;
    let current = app.keys_of(second).await;
    assert_eq!(app.backend.gateway().apply_late_requests().await, 2);

    assert_eq!(app.files_exist(&retired), [false, false]);
    assert_eq!(app.files_exist(&current), [true, true]);
    app.assert_served(second).await;
    app.end_waiting().await;
    assert_eq!(app.delete_retired().await.deleted, 2);
    assert!(app.queued().await.is_empty());
    app.assert_served(second).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_retired_blobs_in_quarantine(pool: PgPool) {
    let app = TestMedia::new(pool, Backend::local()).await;
    let id = app.upload_ready(&png(16, 16)).await;
    let keys = app.keys_of(id).await;
    app.delete(id).await;

    assert_eq!(retire_unreferenced_blobs(&app.pool).await.unwrap(), 0);
    assert_eq!(app.keys().await, keys);
    assert_eq!(app.retire().await, 2);
    assert!(app.keys().await.is_empty());
    let quarantined: bool = sqlx::query_scalar(
        "SELECT bool_and(next_attempt_at = retired_at + interval '24 hours' AND attempts = 0)
         FROM media_blob_deletions",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert!(quarantined);
    app.execute("UPDATE media_blob_deletions SET next_attempt_at = now() + interval '1 minute'")
        .await;

    assert_eq!(app.delete_retired().await, BlobDeletions::default());
    assert_eq!(app.files_exist(&keys), [true, true]);
}

#[sqlx::test(migrations = "../migrations")]
async fn retires_blobs_and_queues_their_deletion_atomically(pool: PgPool) {
    let app = TestMedia::new(pool, Backend::local()).await;
    let id = app.upload_ready(&png(16, 16)).await;
    let keys = app.keys_of(id).await;
    app.delete(id).await;
    app.queue_deletion(&keys[0].0, keys[0].1, 0).await;
    app.age_blobs().await;

    let error = retire_unreferenced_blobs(&app.pool).await.unwrap_err();

    assert_eq!(database_code(&error), UNIQUE_VIOLATION);
    assert_eq!(app.keys().await, keys);
    assert_eq!(app.queued().await.len(), 1);
    assert_eq!(app.files_exist(&keys), [true, true]);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_reused_and_changed_generations(pool: PgPool) {
    let app = TestMedia::new(pool, Backend::local()).await;
    let id = app.upload_ready(&png(16, 16)).await;

    let reused =
        sqlx::query("INSERT INTO media_blobs (sha256, byte_size, generation) VALUES ($1, 1, $2)")
            .bind(sha256(b"legacy"))
            .bind(LEGACY_GENERATION)
            .execute(&app.pool)
            .await
            .unwrap_err();
    let changed = sqlx::query("UPDATE media_blobs SET generation = gen_random_uuid()")
        .execute(&app.pool)
        .await
        .unwrap_err();
    let invalid = sqlx::query(
        "INSERT INTO media_blob_deletions (sha256, generation, byte_size, next_attempt_at)
         VALUES ('\\x00', gen_random_uuid(), 1, now())",
    )
    .execute(&app.pool)
    .await
    .unwrap_err();

    assert_eq!(database_code(&reused), RESTRICT_VIOLATION);
    assert_eq!(database_code(&changed), RESTRICT_VIOLATION);
    assert_eq!(database_code(&invalid), CHECK_VIOLATION);
    app.assert_served(id).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn late_workers_never_publish_replaced_generations(pool: PgPool) {
    let app = TestMedia::new(pool, Backend::s3().await).await;
    let faults = app.backend.faults();
    let image = png(16, 16);
    let delayed = app.upload(&image).await;
    faults.set(Operation::Put, "/blobs/", Fault::Pause);
    let worker = app.spawn_processing();
    wait_for_paused_requests(faults, 1).await;
    let registered = app.keys().await;
    assert_eq!(registered.len(), 2);
    assert_eq!(app.retire().await, 1);
    faults.clear();

    let parallel = app.upload_ready(&image).await;
    let current = app.keys_of(parallel).await;
    assert_ne!(current, registered);
    faults.resume.notify_waiters();
    assert!(worker.await.unwrap());

    assert_eq!(app.status(delayed).await, "pending");
    let variants: i64 =
        sqlx::query_scalar("SELECT count(*) FROM media_variants WHERE media_id = $1")
            .bind(delayed)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(variants, 0);
    app.make_available(delayed).await;
    app.process_next().await;
    assert_eq!(app.status(delayed).await, "ready");
    assert_eq!(app.keys_of(delayed).await, current);
    app.end_waiting().await;
    assert_eq!(app.delete_retired().await.deleted, 1);
    app.assert_served(delayed).await;
    app.assert_served(parallel).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn late_workers_never_publish_retired_generations(pool: PgPool) {
    let app = TestMedia::new(pool, Backend::s3().await).await;
    let faults = app.backend.faults();
    let delayed = app.upload(&png(16, 16)).await;
    faults.set(Operation::Put, "/blobs/", Fault::Pause);
    let worker = app.spawn_processing();
    wait_for_paused_requests(faults, 1).await;
    assert_eq!(app.retire().await, 1);
    faults.clear();
    faults.resume.notify_waiters();
    assert!(worker.await.unwrap());

    assert_eq!(app.status(delayed).await, "pending");
    app.make_available(delayed).await;
    app.process_next().await;
    let current = app.keys_of(delayed).await;
    app.end_waiting().await;
    assert_eq!(app.delete_retired().await.deleted, 1);
    assert_eq!(app.files_exist(&current), [true, true]);
    app.assert_served(delayed).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn completions_wait_for_concurrent_retirements(pool: PgPool) {
    let app = TestMedia::new(pool, Backend::s3().await).await;
    let faults = app.backend.faults();
    let id = app.upload(&png(16, 16)).await;
    faults.set(Operation::Put, "/blobs/", Fault::Pause);
    let worker = app.spawn_processing();
    wait_for_paused_requests(faults, 1).await;

    let mut retirement = app.pool.begin().await.unwrap();
    let retired = sqlx::query(
        "DELETE FROM media_blobs
         WHERE NOT EXISTS (SELECT 1 FROM media WHERE media.sha256 = media_blobs.sha256)",
    )
    .execute(&mut *retirement)
    .await
    .unwrap();
    assert_eq!(retired.rows_affected(), 1);
    faults.clear();
    faults.resume.notify_waiters();
    wait_until(|| async { app.lock_waiters().await == 1 }).await;
    retirement.commit().await.unwrap();
    assert!(worker.await.unwrap());

    assert_eq!(app.status(id).await, "pending");
    app.make_available(id).await;
    app.process_next().await;
    app.assert_served(id).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn expired_leases_do_not_complete_media(pool: PgPool) {
    let app = TestMedia::new(pool, Backend::s3().await).await;
    let faults = app.backend.faults();
    let id = app.upload(&png(16, 16)).await;
    faults.set(Operation::Put, "/blobs/", Fault::Pause);
    let expired = app.spawn_processing();
    wait_for_paused_requests(faults, 1).await;
    faults.clear();

    app.make_available(id).await;
    app.process_next().await;
    assert_eq!(app.status(id).await, "ready");
    let keys = app.keys_of(id).await;
    faults.resume.notify_waiters();
    assert!(expired.await.unwrap());

    assert_eq!(app.status(id).await, "ready");
    assert_eq!(app.keys_of(id).await, keys);
    assert_eq!(app.retire().await, 0);
    app.assert_served(id).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn resumes_interrupted_processing(pool: PgPool) {
    let app = TestMedia::new(pool, Backend::s3().await).await;
    let faults = app.backend.faults();
    let id = app.upload(&png(16, 16)).await;
    faults.set(Operation::Put, "/blobs/", Fault::Pause);
    let interrupted = app.spawn_processing();
    wait_for_paused_requests(faults, 1).await;
    interrupted.abort();
    assert!(interrupted.await.unwrap_err().is_cancelled());
    assert_eq!(app.status(id).await, "processing");
    faults.clear();
    assert_eq!(app.retire().await, 1);

    app.make_available(id).await;
    app.process_next().await;
    app.end_waiting().await;
    assert_eq!(app.delete_retired().await.deleted, 1);

    assert_eq!(app.status(id).await, "ready");
    app.assert_served(id).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn late_writes_never_reach_active_generations(pool: PgPool) {
    let app = TestMedia::new(pool, Backend::s3().await).await;
    let faults = app.backend.faults();
    let image = png(16, 16);
    let failed = app.upload(&image).await;
    faults.set(Operation::Put, "/blobs/", Fault::DenyThenApply);
    app.process_next().await;
    assert_eq!(app.status(failed).await, "pending");
    faults.clear();
    let retired = app.keys().await;
    app.delete(failed).await;
    assert_eq!(app.retire().await, 2);
    app.end_waiting().await;
    assert_eq!(app.delete_retired().await.deleted, 2);

    let current = app.upload_ready(&image).await;
    let keys = app.keys_of(current).await;
    let read_files = || -> Vec<Vec<u8>> {
        keys.iter()
            .map(|key| std::fs::read(app.file(key)).unwrap())
            .collect()
    };
    let contents = read_files();
    assert_eq!(app.backend.gateway().apply_late_requests().await, 1);

    assert!(generations(&keys).is_disjoint(&generations(&retired)));
    let reappeared = app.files_exist(&retired);
    assert_eq!(reappeared.iter().filter(|exists| **exists).count(), 1);
    assert_eq!(read_files(), contents);
    app.assert_served(current).await;
}

async fn assert_failures_do_not_block_others(
    app: &TestMedia,
    block: impl Fn(&Path),
    unblock: impl Fn(&Path),
) {
    let media = app.upload_ready(&png(16, 16)).await;
    let blocked = app.keys_of(media).await.remove(0);
    app.delete(media).await;
    assert_eq!(app.retire().await, 2);
    app.end_waiting().await;
    let blocked_file = app.file(&blocked);
    block(&blocked_file);

    let first = app.delete_retired().await;
    assert_eq!((first.deleted, first.failed), (1, 1));
    assert_eq!(first.stuck, None);
    assert_eq!(app.queued().await, [(blocked.0, blocked.1, 1)]);
    assert!(app.queued_failures().await[0].is_some());
    assert_eq!(app.delete_retired().await, BlobDeletions::default());

    for attempt in 2..=9 {
        let healthy = app.upload_ready(&png(16 + 2 * attempt, 16)).await;
        app.delete(healthy).await;
        assert_eq!(app.retire().await, 2);
        app.end_waiting().await;
        let deletions = app.delete_retired().await;
        assert_eq!((deletions.deleted, deletions.failed), (2, 1));
        assert_eq!(deletions.stuck.is_some(), attempt >= 8, "{attempt}");
        if let Some(stuck) = deletions.stuck {
            assert_eq!(stuck.blobs, 1);
            assert!(stuck.bytes > 0);
            assert_eq!(stuck.failures.len(), 1);
        }
    }

    unblock(&blocked_file);
    app.end_waiting().await;
    let recovered = app.delete_retired().await;
    assert_eq!((recovered.deleted, recovered.failed), (1, 0));
    assert!(app.queued().await.is_empty());
    assert!(!blocked_file.exists());
}

#[sqlx::test(migrations = "../migrations")]
async fn failing_deletions_do_not_block_others_with_local_storage(pool: PgPool) {
    let app = TestMedia::new(pool, Backend::local()).await;
    assert_failures_do_not_block_others(
        &app,
        |file| {
            std::fs::remove_file(file).unwrap();
            std::fs::create_dir(file).unwrap();
            std::fs::write(file.join("occupied"), b"x").unwrap();
        },
        |file| std::fs::remove_dir_all(file).unwrap(),
    )
    .await;
}

#[sqlx::test(migrations = "../migrations")]
async fn failing_deletions_do_not_block_others_with_s3_storage(pool: PgPool) {
    let app = TestMedia::new(pool, Backend::s3().await).await;
    let faults = app.backend.faults();
    assert_failures_do_not_block_others(
        &app,
        |file| {
            let name = file.file_name().unwrap().to_str().unwrap();
            faults.set(Operation::Delete, name, Fault::Deny);
        },
        |_| faults.clear(),
    )
    .await;
}

#[sqlx::test(migrations = "../migrations")]
async fn reaches_healthy_blobs_behind_many_failing_ones(pool: PgPool) {
    let app = TestMedia::new(pool, Backend::s3().await).await;
    let failing = Uuid::now_v7();
    for index in 0..20_u8 {
        app.queue_deletion(&sha256(&[index]), failing, 10).await;
    }
    for index in 20..30_u8 {
        app.queue_deletion(&sha256(&[index]), Uuid::now_v7(), 5)
            .await;
    }
    let faults = app.backend.faults();
    faults.set(Operation::Delete, &failing.to_string(), Fault::Deny);

    let (mut deleted, mut failed) = (0, 0);
    for _ in 0..4 {
        let run = app.delete_retired().await;
        assert!(run.failed <= 8, "{run:?}");
        deleted += run.deleted;
        failed += run.failed;
    }

    assert_eq!((deleted, failed), (10, 20));
    let remaining = app.queued().await;
    assert_eq!(remaining.len(), 20);
    assert!(remaining.iter().all(|(_, _, attempts)| *attempts == 1));
    let failures = app.queued_failures().await;
    assert!(
        failures
            .iter()
            .all(|failure| failure.as_deref() == Some("permission_denied"))
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn recovers_after_a_storage_outage(pool: PgPool) {
    let app = TestMedia::new(pool, Backend::s3().await).await;
    let faults = app.backend.faults();
    for index in 0..40_u8 {
        app.queue_deletion(&sha256(&[index]), Uuid::now_v7(), 5)
            .await;
    }
    faults.set(Operation::Delete, "blobs/", Fault::Deny);

    let outage = app.delete_retired().await;
    assert_eq!((outage.deleted, outage.failed), (0, 8));
    faults.clear();
    let recovery = app.delete_retired().await;
    assert_eq!((recovery.deleted, recovery.failed), (32, 0));
    app.end_waiting().await;
    let retries = app.delete_retired().await;
    assert_eq!((retries.deleted, retries.failed), (8, 0));
    assert!(app.queued().await.is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn pending_storage_deletions_hold_no_database_locks(pool: PgPool) {
    let app = TestMedia::new(pool, Backend::s3().await).await;
    let faults = app.backend.faults();
    let image = png(16, 16);
    let first = app.upload_ready(&image).await;
    let retired = app.keys_of(first).await;
    app.delete(first).await;
    app.retire().await;
    app.end_waiting().await;
    faults.set(Operation::Delete, "blobs/", Fault::Pause);
    let deletion = app.spawn_deletion();
    wait_for_paused_requests(faults, 2).await;

    let open_transactions: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_stat_activity
         WHERE datname = current_database() AND state LIKE 'idle in transaction%'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(open_transactions, 0);
    app.execute("SELECT 1 FROM media_blob_deletions FOR UPDATE NOWAIT")
        .await;
    let second = app.upload_ready(&image).await;
    faults.clear();
    faults.resume.notify_waiters();

    assert_eq!(deletion.await.unwrap().deleted, 2);
    assert_eq!(app.files_exist(&retired), [false, false]);
    app.assert_served(second).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn retries_deletions_after_a_crash(pool: PgPool) {
    let app = TestMedia::new(pool, Backend::s3().await).await;
    let faults = app.backend.faults();
    let id = app.upload_ready(&png(16, 16)).await;
    app.delete(id).await;
    app.retire().await;
    app.end_waiting().await;
    faults.set(Operation::Delete, "blobs/", Fault::Pause);
    let crashed = app.spawn_deletion();
    wait_for_paused_requests(faults, 2).await;
    crashed.abort();
    assert!(crashed.await.unwrap_err().is_cancelled());
    faults.clear();

    let queued = app.queued().await;
    assert_eq!(queued.len(), 2);
    assert!(queued.iter().all(|(_, _, attempts)| *attempts == 1));
    assert_eq!(app.delete_retired().await, BlobDeletions::default());
    app.end_waiting().await;
    assert_eq!(app.delete_retired().await.deleted, 2);
    assert!(app.queued().await.is_empty());
}

async fn assert_parallel_collections(app: &TestMedia) {
    const DELETED_MEDIA: u32 = 40;
    const INSTANCES: usize = 4;
    let mut kept = Vec::new();
    for index in 0..DELETED_MEDIA {
        let image = png(16 + index, 16);
        let id = app.upload_ready(&image).await;
        if index % 4 == 0 {
            kept.push(app.upload_ready(&image).await);
        }
        app.delete(id).await;
    }
    app.age_blobs().await;
    let instances: Vec<MediaState> = (0..INSTANCES)
        .map(|_| MediaState::new(app.backend.storage.clone(), &MediaConfig::default()))
        .collect();

    let retirements = join_all(
        instances
            .iter()
            .map(|_| retire_unreferenced_blobs(&app.pool)),
    );
    let reuploads = async {
        let mut ids = Vec::new();
        for index in (1..DELETED_MEDIA).step_by(4) {
            ids.push(app.upload(&png(16 + index, 16)).await);
        }
        ids
    };
    let (retired, reuploaded) = tokio::join!(retirements, reuploads);
    let retired: u64 = retired.into_iter().map(Result::unwrap).sum();
    assert!((50..=60).contains(&retired), "{retired}");
    assert_eq!(app.queued().await.len() as u64, retired);
    app.end_waiting().await;
    let deletions = join_all(
        instances
            .iter()
            .map(|media| delete_retired_blobs(&app.pool, media)),
    );
    let processing = async { while process_next_media(&app.pool, &app.media).await.unwrap() {} };
    let (deletions, ()) = tokio::join!(deletions, processing);
    let deletions: Vec<BlobDeletions> = deletions.into_iter().map(Result::unwrap).collect();

    let deleted: usize = deletions.iter().map(|run| run.deleted).sum();
    assert_eq!(deleted as u64, retired);
    assert!(deletions.iter().all(|run| run.failed == 0));
    assert!(app.queued().await.is_empty());
    for id in kept.into_iter().chain(reuploaded) {
        app.assert_served(id).await;
        let keys = app.keys_of(id).await;
        assert!(app.files_exist(&keys).into_iter().all(|exists| exists));
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn parallel_collections_are_safe_with_local_storage(pool: PgPool) {
    assert_parallel_collections(&TestMedia::new(pool, Backend::local()).await).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn parallel_collections_are_safe_with_s3_storage(pool: PgPool) {
    assert_parallel_collections(&TestMedia::new(pool, Backend::s3().await).await).await;
}

#[derive(Debug)]
struct MigrationsBefore(i64);

impl MigrationSource<'static> for MigrationsBefore {
    fn resolve(
        self,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<Migration>, BoxDynError>> + Send + 'static>> {
        Box::pin(async move {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../migrations");
            let migrator = Migrator::new(path).await?;
            Ok(migrator
                .iter()
                .filter(|migration| migration.version < self.0)
                .cloned()
                .collect())
        })
    }
}

async fn run_previous_migrations(pool: &PgPool) -> Result<(), MigrateError> {
    Migrator::new(MigrationsBefore(BLOB_GENERATIONS_MIGRATION))
        .await?
        .run(pool)
        .await
}

struct PreviousVersion<'a> {
    app: &'a TestMedia,
}

impl PreviousVersion<'_> {
    async fn store_blob(&self, data: &[u8]) -> Vec<u8> {
        let (checksum, generation) = legacy_key(data);
        sqlx::query(
            "INSERT INTO media_blobs (sha256, byte_size) VALUES ($1, $2)
             ON CONFLICT (sha256) DO UPDATE SET written_at = now()",
        )
        .bind(&checksum)
        .bind(i64::try_from(data.len()).unwrap())
        .execute(&self.app.pool)
        .await
        .unwrap();
        let file = self.app.file(&(checksum.clone(), generation));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, data).unwrap();
        checksum
    }

    async fn insert_media(&self, status: &str, original: &[u8], variant: Option<&[u8]>) -> MediaId {
        let checksum = self.store_blob(original).await;
        let id = MediaId::from(Uuid::now_v7());
        sqlx::query(
            "INSERT INTO media
                 (id, owner_id, status, content_type, byte_size, sha256, width, height, attempts,
                  available_at, failure, removed_at, removal_reason)
             VALUES ($1, $2, $3, 'image/png', $4, $5, 16, 16, 1, now() + interval '5 minutes',
                     CASE WHEN $3 = 'failed' THEN 'decoding_failed' END,
                     CASE WHEN $3 = 'removed' THEN now() END,
                     CASE WHEN $3 = 'removed' THEN 'other' END)",
        )
        .bind(id)
        .bind(self.app.owner)
        .bind(status)
        .bind(i64::try_from(original.len()).unwrap())
        .bind(&checksum)
        .execute(&self.app.pool)
        .await
        .unwrap();
        if let Some(variant) = variant {
            let checksum = self.store_blob(variant).await;
            sqlx::query(
                "INSERT INTO media_variants
                     (media_id, name, content_type, width, height, byte_size, sha256)
                 VALUES ($1, 'small', 'image/webp', 16, 16, $2, $3)",
            )
            .bind(id)
            .bind(i64::try_from(variant.len()).unwrap())
            .bind(checksum)
            .execute(&self.app.pool)
            .await
            .unwrap();
        }
        if ["pending", "processing"].contains(&status) {
            let staging = self.app.backend.root.join("staging");
            std::fs::create_dir_all(&staging).unwrap();
            std::fs::write(staging.join(id.to_string()), original).unwrap();
        }
        id
    }
}

async fn generation_of(app: &TestMedia, data: &[u8]) -> Option<Uuid> {
    sqlx::query_scalar("SELECT generation FROM media_blobs WHERE sha256 = $1")
        .bind(sha256(data))
        .fetch_optional(&app.pool)
        .await
        .unwrap()
}

async fn assert_migration_preserves_media(pool: PgPool, backend: Backend) {
    run_previous_migrations(&pool).await.unwrap();
    let app = TestMedia::new(pool, backend).await;
    let previous = PreviousVersion { app: &app };
    let shared_original = png(16, 16);
    let pending_original = png(18, 18);
    let processing_original = png(20, 20);
    let ready = previous
        .insert_media("ready", &shared_original, Some(b"ready variant"))
        .await;
    let twin = previous
        .insert_media("ready", b"twin original", Some(b"ready variant"))
        .await;
    let shared_pending = previous
        .insert_media("pending", &shared_original, None)
        .await;
    let pending = previous
        .insert_media("pending", &pending_original, None)
        .await;
    let processing = previous
        .insert_media("processing", &processing_original, None)
        .await;
    previous
        .insert_media("failed", b"failed original", None)
        .await;
    previous
        .insert_media("removed", b"removed original", Some(b"removed variant"))
        .await;
    previous.store_blob(b"unreferenced").await;
    let contents_before = app.media_contents().await;

    database::run_migrations(&app.pool).await.unwrap();
    database::run_migrations(&app.pool).await.unwrap();

    assert_eq!(app.media_contents().await, contents_before);
    let preserved: [&[u8]; 6] = [
        &shared_original,
        b"ready variant",
        b"twin original",
        b"failed original",
        b"removed original",
        b"removed variant",
    ];
    let queued: [&[u8]; 3] = [&pending_original, &processing_original, b"unreferenced"];
    for data in preserved {
        assert_eq!(generation_of(&app, data).await, Some(LEGACY_GENERATION));
    }
    for data in &queued[..2] {
        let generation = generation_of(&app, data).await.unwrap();
        assert_ne!(generation, LEGACY_GENERATION);
    }
    assert_eq!(generation_of(&app, b"unreferenced").await, None);
    let mut expected = queued.map(|data| (sha256(data), LEGACY_GENERATION, 0));
    expected.sort();
    assert_eq!(app.queued().await, expected);
    for data in preserved.iter().chain(&queued) {
        assert!(app.file(&legacy_key(data)).exists());
    }
    for id in [ready, twin] {
        let (status, body) = app.variant(id).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, b"ready variant".as_slice());
    }

    assert_eq!(app.status(processing).await, "pending");
    app.execute("UPDATE media SET available_at = now()").await;
    while process_next_media(&app.pool, &app.media).await.unwrap() {}
    assert_eq!(app.retire().await, 0);
    assert_eq!(app.delete_retired().await, BlobDeletions::default());
    app.end_waiting().await;
    assert_eq!(app.delete_retired().await.deleted, queued.len());

    for data in preserved {
        assert_eq!(
            std::fs::read(app.file(&legacy_key(data))).unwrap(),
            data.to_vec()
        );
    }
    for data in queued {
        assert!(!app.file(&legacy_key(data)).exists());
    }
    for id in [ready, twin, shared_pending, pending, processing] {
        app.assert_served(id).await;
        let keys = app.keys_of(id).await;
        assert_eq!(app.files_exist(&keys), [true, true]);
    }
}

#[sqlx::test(migrations = false)]
async fn migration_preserves_media_with_local_storage(pool: PgPool) {
    assert_migration_preserves_media(pool, Backend::local()).await;
}

#[sqlx::test(migrations = false)]
async fn migration_preserves_media_with_s3_storage(pool: PgPool) {
    assert_migration_preserves_media(pool, Backend::s3().await).await;
}

#[sqlx::test(migrations = false)]
async fn retired_legacy_keys_are_never_reactivated(pool: PgPool) {
    run_previous_migrations(&pool).await.unwrap();
    let app = TestMedia::new(pool, Backend::local()).await;
    let previous = PreviousVersion { app: &app };
    let (unreferenced, referenced) = (png(16, 16), png(18, 18));
    previous.store_blob(&unreferenced).await;
    let ready = previous
        .insert_media("ready", &referenced, Some(b"variant"))
        .await;
    database::run_migrations(&app.pool).await.unwrap();

    let reuploaded = app.upload_ready(&unreferenced).await;
    app.delete(ready).await;
    assert_eq!(app.retire().await, 2);
    let replaced = app.upload_ready(&referenced).await;

    for data in [&unreferenced, &referenced] {
        std::fs::remove_file(app.file(&legacy_key(data))).unwrap();
    }
    for id in [reuploaded, replaced] {
        assert!(!generations(&app.keys_of(id).await).contains(&LEGACY_GENERATION));
        app.assert_served(id).await;
    }
    app.end_waiting().await;
    assert_eq!(app.delete_retired().await.deleted, 3);
    for id in [reuploaded, replaced] {
        app.assert_served(id).await;
    }
}

#[sqlx::test(migrations = false)]
async fn fences_off_the_previous_version(pool: PgPool) {
    run_previous_migrations(&pool).await.unwrap();
    let app = TestMedia::new(pool, Backend::local()).await;
    let previous = PreviousVersion { app: &app };
    let ready = previous
        .insert_media("ready", &png(16, 16), Some(b"variant"))
        .await;
    let processing = previous
        .insert_media("processing", &png(18, 18), None)
        .await;
    database::run_migrations(&app.pool).await.unwrap();

    let registration = sqlx::query(
        "INSERT INTO media_blobs (sha256, byte_size) VALUES ($1, 7)
         ON CONFLICT (sha256) DO UPDATE SET written_at = now()",
    )
    .bind(sha256(b"variant"))
    .execute(&app.pool)
    .await
    .unwrap_err();
    assert_eq!(database_code(&registration), UNDEFINED_COLUMN);
    let implicit = sqlx::query(
        "INSERT INTO media_blobs (sha256, byte_size) VALUES ($1, 7)
         ON CONFLICT (sha256) DO NOTHING",
    )
    .bind(sha256(b"variant"))
    .execute(&app.pool)
    .await
    .unwrap_err();
    assert_eq!(database_code(&implicit), NOT_NULL_VIOLATION);
    let collection = sqlx::query(
        "SELECT sha256 FROM media_blobs WHERE written_at < now() FOR UPDATE SKIP LOCKED",
    )
    .execute(&app.pool)
    .await
    .unwrap_err();
    assert_eq!(database_code(&collection), UNDEFINED_COLUMN);
    let completion = sqlx::query(
        "UPDATE media SET status = 'ready', width = 18, height = 18, updated_at = now()
         WHERE id = $1 AND attempts = 1 AND status = 'processing'",
    )
    .bind(processing)
    .execute(&app.pool)
    .await
    .unwrap();
    assert_eq!(completion.rows_affected(), 0);
    assert!(matches!(
        run_previous_migrations(&app.pool).await,
        Err(MigrateError::VersionMissing(BLOB_GENERATIONS_MIGRATION))
    ));
    app.assert_served(ready).await;
}
