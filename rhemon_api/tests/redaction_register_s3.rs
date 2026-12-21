// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{
    convert::Infallible,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    body::{Body, Bytes},
    http::{Method, Request, Response, StatusCode},
};
use http_body_util::BodyExt;
use hyper_util::{
    rt::{TokioExecutor, TokioIo},
    server::conn::auto::Builder as ConnectionBuilder,
    service::TowerToHyperService,
};
use rhemon_api::{
    config::{
        RedactionRegisterConfig, RedactionRegisterLocation, RedactionRegisterS3Config,
        S3StorageConfig,
    },
    document_reads::DocumentReads,
    redactions::{EntryKind, EntryRef, EntryWrite, RedactionRegister, reapply_redactions},
};
use sqlx::PgPool;
use tokio::net::TcpListener;
use uuid::Uuid;

const BUCKET: &str = "rhemon-register";
const RETENTION: Duration = Duration::from_secs(3600);
const EMPTY_LISTING: &str = "<ListBucketResult><IsTruncated>false</IsTruncated></ListBucketResult>";
const LAST_MODIFIED: &str = "Wed, 21 Oct 2015 07:28:00 GMT";

struct Recorded {
    method: Method,
    path: String,
    if_none_match: Option<String>,
    body: Bytes,
}

#[derive(Clone)]
struct ObjectServer {
    requests: Arc<Mutex<Vec<Recorded>>>,
    stored: Arc<Mutex<Option<Bytes>>>,
    listings: Arc<Mutex<usize>>,
}

impl ObjectServer {
    async fn start() -> (Self, String) {
        let server = Self {
            requests: Arc::default(),
            stored: Arc::default(),
            listings: Arc::default(),
        };
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let served = server.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let server = served.clone();
                tokio::spawn(async move {
                    let service = tower::service_fn(move |request| {
                        let server = server.clone();
                        async move { Ok::<_, Infallible>(server.respond(request).await) }
                    });
                    let _ = ConnectionBuilder::new(TokioExecutor::new())
                        .serve_connection(TokioIo::new(stream), TowerToHyperService::new(service))
                        .await;
                });
            }
        });
        (server, endpoint)
    }

    async fn respond(&self, request: Request<hyper::body::Incoming>) -> Response<Body> {
        let (parts, body) = request.into_parts();
        let body = body.collect().await.unwrap().to_bytes();
        self.requests.lock().unwrap().push(Recorded {
            method: parts.method.clone(),
            path: parts.uri.path().to_owned(),
            if_none_match: parts
                .headers
                .get("if-none-match")
                .map(|value| value.to_str().unwrap().to_owned()),
            body,
        });
        if parts
            .uri
            .query()
            .is_some_and(|query| query.contains("list-type=2"))
        {
            *self.listings.lock().unwrap() += 1;
            return Response::builder()
                .status(StatusCode::OK)
                .body(Body::from(EMPTY_LISTING))
                .unwrap();
        }
        let stored = self.stored.lock().unwrap().clone();
        match (parts.method, stored) {
            (Method::PUT, None) => Response::builder()
                .status(StatusCode::OK)
                .header("etag", "\"created\"")
                .body(Body::empty())
                .unwrap(),
            (Method::PUT, Some(_)) => Response::builder()
                .status(StatusCode::PRECONDITION_FAILED)
                .body(Body::from(
                    "<Error><Code>PreconditionFailed</Code></Error>".to_owned(),
                ))
                .unwrap(),
            (Method::GET, Some(stored)) => Response::builder()
                .status(StatusCode::OK)
                .header("etag", "\"existing\"")
                .header("last-modified", LAST_MODIFIED)
                .header("content-length", stored.len())
                .body(Body::from(stored))
                .unwrap(),
            _ => Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Body::from(
                    "<Error><Code>NoSuchKey</Code></Error>".to_owned(),
                ))
                .unwrap(),
        }
    }

    fn store(&self, body: &'static [u8]) {
        *self.stored.lock().unwrap() = Some(Bytes::from_static(body));
    }
}

fn register_at(endpoint: &str) -> RedactionRegister {
    RedactionRegister::from_config(&RedactionRegisterConfig {
        location: RedactionRegisterLocation::S3(RedactionRegisterS3Config {
            storage: S3StorageConfig {
                bucket: BUCKET.to_owned(),
                region: "us-east-1".to_owned(),
                endpoint: Some(endpoint.to_owned()),
                access_key_id: "rhemon-test".to_owned(),
                secret_access_key: "rhemon-test-secret".to_owned(),
                virtual_hosted_style: false,
            },
            prefix: String::new(),
        }),
        retention: RETENTION,
    })
    .unwrap()
}

fn entry() -> EntryRef {
    EntryRef {
        kind: EntryKind::Redaction,
        id: Uuid::now_v7(),
    }
}

#[tokio::test]
async fn creates_an_entry_only_if_none_exists() {
    let (server, endpoint) = ObjectServer::start().await;
    let register = register_at(&endpoint);
    let reference = entry();

    let written = register
        .put_entry(reference, Bytes::from_static(b"{\"entry\":1}"))
        .await
        .unwrap();

    assert_eq!(written, EntryWrite::Written);
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, Method::PUT);
    assert_eq!(
        requests[0].path,
        format!("/{BUCKET}/redaction-register/{}.json", reference.id)
    );
    assert_eq!(requests[0].if_none_match.as_deref(), Some("*"));
    assert_eq!(requests[0].body.as_ref(), b"{\"entry\":1}");
}

#[tokio::test]
async fn accepts_an_identical_existing_entry() {
    let (server, endpoint) = ObjectServer::start().await;
    server.store(b"{\"entry\":1}");
    let register = register_at(&endpoint);

    let written = register
        .put_entry(entry(), Bytes::from_static(b"{\"entry\":1}"))
        .await
        .unwrap();

    assert_eq!(written, EntryWrite::Identical);
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests[0].method, Method::PUT);
    assert_eq!(requests[0].if_none_match.as_deref(), Some("*"));
    assert!(requests.iter().any(|request| request.method == Method::GET));
}

#[tokio::test]
async fn reports_a_different_existing_entry_as_a_conflict() {
    let (server, endpoint) = ObjectServer::start().await;
    server.store(b"{\"entry\":1}");
    let register = register_at(&endpoint);

    let written = register
        .put_entry(entry(), Bytes::from_static(b"{\"entry\":2}"))
        .await
        .unwrap();

    assert_eq!(written, EntryWrite::Different);
    assert_eq!(
        server
            .requests
            .lock()
            .unwrap()
            .iter()
            .filter(|request| request.method == Method::PUT)
            .count(),
        1
    );
}

#[tokio::test]
async fn creates_the_identity_only_if_none_exists() {
    let (server, endpoint) = ObjectServer::start().await;
    let register = register_at(&endpoint);

    let written = register.put_identity(Uuid::now_v7()).await.unwrap();

    assert_eq!(written, EntryWrite::Written);
    let requests = server.requests.lock().unwrap();
    assert_eq!(
        requests[0].path,
        format!("/{BUCKET}/redaction-register/identity.json")
    );
    assert_eq!(requests[0].if_none_match.as_deref(), Some("*"));
}

#[sqlx::test(migrations = "../migrations")]
async fn a_replay_lists_the_register_only_once(pool: PgPool) {
    let (server, endpoint) = ObjectServer::start().await;
    server.store(b"{\"version\":1,\"register_id\":\"00000000-0000-7000-8000-000000000001\"}");

    let report = reapply_redactions(
        &pool,
        &register_at(&endpoint),
        &DocumentReads::default(),
        None,
    )
    .await
    .unwrap();

    assert!(report.identity_adopted);
    assert_eq!(*server.listings.lock().unwrap(), 1);
}
