// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{convert::Infallible, net::SocketAddr, num::NonZeroUsize, task::Poll, time::Duration};

use axum::{
    Router,
    body::{Body, Bytes},
    extract::ConnectInfo,
    http::{
        Method, Request, StatusCode,
        header::{CONTENT_LENGTH, CONTENT_TYPE, COOKIE, SET_COOKIE},
    },
    response::Response,
};
use futures_util::stream;
use http_body_util::BodyExt;
use rhemon_api::{
    accounts::{
        EmailVerificationLimits, PasswordHasher, RecipientHashKey, Registration,
        confirm_email_verification, issue_email_verification, register_user,
    },
    app::build_router,
    client_ip::TrustedProxies,
    config::{ArticleConfig, EmailVerificationConfig, RegistrationConfig, SessionConfig},
    state::AppState,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::{sync::oneshot, task::JoinHandle};
use tower::ServiceExt;

const CLIENT: &str = "198.51.100.7";
const PASSWORD: &str = "correct horse battery staple";
const UNLIMITED_REQUESTS: u32 = 1_000;
const CSRF_HEADER: &str = "x-csrf-token";
const VALIDITY: Duration = Duration::from_secs(3600);
const DECLARED_BODY_BYTES: usize = 4 * 1024 * 1024;

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";

struct Session {
    cookie: String,
    csrf_token: String,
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

const RECEPTION_WAIT_LIMIT: Duration = Duration::from_secs(30);

fn stalled_body() -> Body {
    Body::from_stream(stream::pending::<Result<Bytes, Infallible>>())
}

fn signalling_stalled_body() -> (Body, oneshot::Receiver<()>) {
    let (polled, receiver) = oneshot::channel();
    let mut polled = Some(polled);
    let body = Body::from_stream(stream::poll_fn(
        move |_| -> Poll<Option<Result<Bytes, Infallible>>> {
            if let Some(polled) = polled.take() {
                polled.send(()).ok();
            }
            Poll::Pending
        },
    ));
    (body, receiver)
}

struct Stalled {
    task: JoinHandle<()>,
    receiving: oneshot::Receiver<()>,
}

async fn wait_until_receiving(stalled: &mut [Stalled]) {
    for request in stalled {
        tokio::time::timeout(RECEPTION_WAIT_LIMIT, &mut request.receiving)
            .await
            .unwrap()
            .unwrap();
    }
}

impl TestApp {
    fn new(pool: PgPool) -> Self {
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
            &ArticleConfig::default(),
            TrustedProxies::default(),
            None,
        ));
        Self { router, pool }
    }

    fn request(
        method: Method,
        path: &str,
        session: Option<&Session>,
        body: Body,
        length: usize,
    ) -> Request<Body> {
        let mut builder = Request::builder()
            .method(method)
            .uri(path)
            .header(CONTENT_TYPE, "application/json")
            .header(CONTENT_LENGTH, length);
        if let Some(session) = session {
            builder = builder
                .header(COOKIE, &session.cookie)
                .header(CSRF_HEADER, &session.csrf_token);
        }
        let mut request = builder.body(body).unwrap();
        let peer = SocketAddr::new(CLIENT.parse().unwrap(), 50_000);
        request.extensions_mut().insert(ConnectInfo(peer));
        request
    }

    async fn send(&self, request: Request<Body>) -> (Response, Value) {
        let response = self.router.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let bytes = body.collect().await.unwrap().to_bytes();
        let value = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        };
        (Response::from_parts(parts, Body::empty()), value)
    }

    async fn send_json(
        &self,
        method: Method,
        path: &str,
        session: Option<&Session>,
        body: &Value,
    ) -> (StatusCode, Value) {
        let body = confirm_licence(path, body).to_string();
        let length = body.len();
        let (response, value) = self
            .send(Self::request(
                method,
                path,
                session,
                Body::from(body),
                length,
            ))
            .await;
        (response.status(), value)
    }

    fn start_stalled(&self, method: Method, path: &str, session: &Session) -> Stalled {
        let router = self.router.clone();
        let (body, receiving) = signalling_stalled_body();
        let request = Self::request(method, path, Some(session), body, DECLARED_BODY_BYTES);
        let task = tokio::spawn(async move {
            router.oneshot(request).await.ok();
        });
        Stalled { task, receiving }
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

        let body = json!({ "identifier": username, "password": PASSWORD }).to_string();
        let length = body.len();
        let (response, value) = self
            .send(Self::request(
                Method::POST,
                "/api/v1/auth/login",
                None,
                Body::from(body),
                length,
            ))
            .await;
        assert_eq!(response.status(), StatusCode::OK, "{value}");
        let cookie = response.headers()[SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();
        Session {
            cookie,
            csrf_token: value["csrf_token"].as_str().unwrap().to_owned(),
        }
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn slow_senders_do_not_hold_the_document_slots(pool: PgPool) {
    let app = TestApp::new(pool);
    let slow_author = app.sign_in("slow_author").await;
    let slow_editor = app.sign_in("slow_editor").await;
    let author = app.sign_in("author").await;
    let mut stalled = [
        app.start_stalled(Method::POST, "/api/v1/articles", &slow_author),
        app.start_stalled(Method::POST, "/api/v1/articles", &slow_author),
        app.start_stalled(Method::POST, "/api/v1/drafts", &slow_editor),
        app.start_stalled(Method::POST, "/api/v1/drafts", &slow_editor),
    ];
    wait_until_receiving(&mut stalled).await;

    let (created, article) = app
        .send_json(
            Method::POST,
            "/api/v1/articles",
            Some(&author),
            &json!({
                "slug": "rhemon",
                "language": "en",
                "summary": "",
                "document": document("Rhemon")
            }),
        )
        .await;
    let (drafted, draft) = app
        .send_json(
            Method::POST,
            "/api/v1/drafts",
            Some(&author),
            &json!({ "kind": "article", "document": document("Draft") }),
        )
        .await;

    assert_eq!(created, StatusCode::CREATED, "{article}");
    assert_eq!(drafted, StatusCode::CREATED, "{draft}");
    for request in stalled {
        assert!(!request.task.is_finished());
        request.task.abort();
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_concurrent_bodies_per_account(pool: PgPool) {
    let app = TestApp::new(pool);
    let slow_author = app.sign_in("slow_author").await;
    let mut stalled = [
        app.start_stalled(Method::POST, "/api/v1/articles", &slow_author),
        app.start_stalled(Method::POST, "/api/v1/drafts", &slow_author),
    ];
    wait_until_receiving(&mut stalled).await;

    let (status, body) = app
        .send_json(
            Method::POST,
            "/api/v1/drafts",
            Some(&slow_author),
            &json!({ "kind": "article", "document": document("Draft") }),
        )
        .await;

    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert_eq!(body["error"]["code"], "too_many_concurrent_requests");
    for request in stalled {
        request.task.abort();
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_declared_bodies_above_the_write_limit(pool: PgPool) {
    let app = TestApp::new(pool);
    let author = app.sign_in("author").await;

    let (response, body) = app
        .send(TestApp::request(
            Method::POST,
            "/api/v1/articles",
            Some(&author),
            stalled_body(),
            8 * 1024 * 1024 + 1,
        ))
        .await;

    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE, "{body}");
    assert_eq!(body["error"]["code"], "request_body_too_large");
}
