// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{collections::HashSet, net::SocketAddr, num::NonZeroUsize, sync::Arc, time::Duration};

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
const MAX_WATCHED_ARTICLES: i32 = 1_000;
const WATCHLIST: &str = "/api/v1/account/watchlist";
const NOTIFICATIONS: &str = "/api/v1/account/notifications";
const UNREAD_COUNT: &str = "/api/v1/account/notifications/unread-count";
const READ: &str = "/api/v1/account/notifications/read";

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";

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

fn licence() -> Value {
    json!({
        "key": rhemon_api::licences::CURRENT_LICENCE_KEY,
        "terms_version": rhemon_api::licences::CURRENT_TERMS_VERSION
    })
}

fn watch_path(article: &str) -> String {
    format!("{WATCHLIST}/{article}")
}

struct Session {
    user_id: IdentityId,
    cookie: String,
    csrf_token: String,
}

#[derive(Debug)]
struct ApiResponse {
    status: StatusCode,
    headers: HeaderMap,
    body: Value,
}

impl ApiResponse {
    fn expect(self, status: StatusCode) -> Self {
        assert_eq!(self.status, status, "{}", self.body);
        self
    }

    fn expect_error(self, status: StatusCode, code: &str) -> Self {
        let response = self.expect(status);
        assert_eq!(response.body["error"]["code"], code, "{}", response.body);
        response
    }

    fn id(&self) -> String {
        self.body["id"].as_str().unwrap().to_owned()
    }
}

#[derive(Clone)]
struct TestApp {
    router: Router,
    pool: PgPool,
    _register_directory: Arc<tempfile::TempDir>,
}

impl TestApp {
    fn new(pool: PgPool) -> Self {
        let register_directory = tempfile::tempdir().unwrap();
        let register = RedactionRegister::local(register_directory.path(), VALIDITY).unwrap();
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
        .with_redaction_register(Arc::new(register));
        Self {
            router: build_router(state),
            pool,
            _register_directory: Arc::new(register_directory),
        }
    }

    async fn dispatch(&self, mut request: Request<Body>) -> ApiResponse {
        let peer = SocketAddr::new(CLIENT.parse().unwrap(), 50_000);
        request.extensions_mut().insert(ConnectInfo(peer));
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        ApiResponse {
            status,
            headers,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        }
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        session: Option<&Session>,
        with_csrf_token: bool,
        body: Option<Value>,
    ) -> ApiResponse {
        let mut builder = Request::builder().method(method).uri(path);
        if let Some(session) = session {
            builder = builder.header(COOKIE, &session.cookie);
            if with_csrf_token {
                builder = builder.header(CSRF_HEADER, &session.csrf_token);
            }
        }
        let request = match body {
            Some(body) => builder
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string())),
            None => builder.body(Body::empty()),
        };
        self.dispatch(request.unwrap()).await
    }

    async fn write(
        &self,
        method: Method,
        path: &str,
        session: &Session,
        body: Option<Value>,
    ) -> ApiResponse {
        self.send(method, path, Some(session), true, body).await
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

        let login = json!({ "identifier": username, "password": PASSWORD });
        let response = self
            .send(Method::POST, "/api/v1/auth/login", None, false, Some(login))
            .await
            .expect(StatusCode::OK);
        let cookie = response.headers[SET_COOKIE].to_str().unwrap();
        Session {
            user_id,
            cookie: cookie.split(';').next().unwrap().to_owned(),
            csrf_token: response.body["csrf_token"].as_str().unwrap().to_owned(),
        }
    }

    async fn read(&self, session: &Session, path: &str) -> Value {
        let response = self
            .send(Method::GET, path, Some(session), false, None)
            .await
            .expect(StatusCode::OK);
        assert_eq!(response.headers[CACHE_CONTROL], "no-store");
        response.body
    }

    async fn create_article(&self, session: &Session, slug: &str) -> Value {
        let body = json!({
            "slug": slug,
            "language": "en",
            "summary": "Created",
            "document": document(slug),
            "licence": licence()
        });
        self.write(Method::POST, "/api/v1/articles", session, Some(body))
            .await
            .expect(StatusCode::CREATED)
            .body
    }

    async fn publish(&self, session: &Session, article: &Value, title: &str) -> String {
        let id = article["id"].as_str().unwrap();
        let head: Uuid = sqlx::query_scalar("SELECT head_revision_id FROM articles WHERE id = $1")
            .bind(Uuid::parse_str(id).unwrap())
            .fetch_one(&self.pool)
            .await
            .unwrap();
        let body = json!({
            "base_revision_id": head,
            "summary": title,
            "document": document(title),
            "licence": licence()
        });
        self.write(
            Method::POST,
            &format!("/api/v1/articles/{id}/revisions"),
            session,
            Some(body),
        )
        .await
        .expect(StatusCode::CREATED)
        .body["revision"]["id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    async fn comment(&self, session: &Session, article: &Value, parent: Option<&str>) -> String {
        let id = article["id"].as_str().unwrap();
        let body = json!({
            "id": Uuid::now_v7(),
            "body": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Hello" }] }],
            "parent_id": parent
        });
        self.write(
            Method::POST,
            &format!("/api/v1/articles/{id}/discussion/comments"),
            session,
            Some(body),
        )
        .await
        .expect(StatusCode::CREATED)
        .id()
    }

    async fn watch(&self, session: &Session, article: &Value) {
        self.write(
            Method::PUT,
            &watch_path(article["id"].as_str().unwrap()),
            session,
            None,
        )
        .await
        .expect(StatusCode::NO_CONTENT);
    }

    async fn fill_watchlist(&self, session: &Session, articles: i32) {
        let mut transaction = self.pool.begin().await.unwrap();
        sqlx::query("SET LOCAL session_replication_role = 'replica'")
            .execute(&mut *transaction)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO article_watches (identity_id, article_id)
             SELECT $1, gen_random_uuid() FROM generate_series(1, $2)",
        )
        .bind(session.user_id)
        .bind(articles)
        .execute(&mut *transaction)
        .await
        .unwrap();
        transaction.commit().await.unwrap();
    }

    async fn unread(&self, session: &Session) -> i64 {
        let count = self.read(session, UNREAD_COUNT).await;
        assert_eq!(count["capped"], false);
        count["unread"].as_i64().unwrap()
    }

    async fn mark_read(&self, session: &Session, until: &str) -> ApiResponse {
        self.write(Method::POST, READ, session, Some(json!({ "until": until })))
            .await
    }
}

fn events(page: &Value) -> Vec<(String, String)> {
    page["notifications"]
        .as_array()
        .unwrap()
        .iter()
        .map(|event| {
            (
                event["kind"].as_str().unwrap().to_owned(),
                event["id"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn event(kind: &str, id: &str) -> (String, String) {
    (kind.to_owned(), id.to_owned())
}

#[sqlx::test(migrations = "../migrations")]
async fn watches_and_unwatches_articles(pool: PgPool) {
    let app = TestApp::new(pool);
    let ada = app.sign_in("ada").await;
    let grace = app.sign_in("grace").await;
    let first = app.create_article(&ada, "first").await;
    let second = app.create_article(&ada, "second").await;
    app.watch(&grace, &first).await;
    app.watch(&grace, &first).await;
    app.watch(&grace, &second).await;

    let page = app.read(&grace, &format!("{WATCHLIST}?limit=1")).await;
    assert_eq!(page["articles"][0]["article"]["id"], second["id"]);
    assert_eq!(page["articles"].as_array().unwrap().len(), 1);
    let cursor = page["next_cursor"].as_str().unwrap();
    let page = app
        .read(&grace, &format!("{WATCHLIST}?limit=1&cursor={cursor}"))
        .await;
    assert_eq!(page["articles"][0]["article"]["id"], first["id"]);
    assert_eq!(page["next_cursor"], Value::Null);

    assert_eq!(
        app.read(&grace, &watch_path("en:first")).await["watching"],
        true
    );
    assert_eq!(
        app.read(&ada, &watch_path("en:first")).await["watching"],
        false
    );
    for _ in 0..2 {
        app.write(Method::DELETE, &watch_path("en:first"), &grace, None)
            .await
            .expect(StatusCode::NO_CONTENT);
    }
    assert_eq!(
        app.read(&grace, &watch_path("en:first")).await["watching"],
        false
    );
    assert_eq!(app.read(&ada, WATCHLIST).await["articles"], json!([]));
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_a_session_and_a_csrf_token(pool: PgPool) {
    let app = TestApp::new(pool);
    let ada = app.sign_in("ada").await;
    let article = app.create_article(&ada, "article").await;
    let watched = watch_path(article["id"].as_str().unwrap());

    for path in [WATCHLIST, &watched, NOTIFICATIONS, UNREAD_COUNT] {
        app.send(Method::GET, path, None, false, None)
            .await
            .expect(StatusCode::UNAUTHORIZED);
    }
    for (method, path) in [
        (Method::PUT, watched.as_str()),
        (Method::DELETE, &watched),
        (Method::POST, READ),
    ] {
        app.send(method, path, Some(&ada), false, Some(json!({})))
            .await
            .expect(StatusCode::FORBIDDEN);
    }
    app.write(Method::PUT, &watch_path("en:missing"), &ada, None)
        .await
        .expect(StatusCode::NOT_FOUND);
    app.mark_read(&ada, &Uuid::now_v7().to_string())
        .await
        .expect(StatusCode::NOT_FOUND);
    app.mark_read(&ada, "yesterday")
        .await
        .expect_error(StatusCode::BAD_REQUEST, "invalid_request_body");
    for path in [WATCHLIST, NOTIFICATIONS] {
        app.send(
            Method::GET,
            &format!("{path}?cursor=broken"),
            Some(&ada),
            false,
            None,
        )
        .await
        .expect_error(StatusCode::BAD_REQUEST, "invalid_cursor");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_the_watchlist(pool: PgPool) {
    let app = TestApp::new(pool);
    let ada = app.sign_in("ada").await;
    let article = app.create_article(&ada, "article").await;
    let watched = app.create_article(&ada, "watched").await;
    app.fill_watchlist(&ada, MAX_WATCHED_ARTICLES - 1).await;

    app.watch(&ada, &watched).await;
    app.watch(&ada, &watched).await;
    app.write(
        Method::PUT,
        &watch_path(article["id"].as_str().unwrap()),
        &ada,
        None,
    )
    .await
    .expect_error(StatusCode::CONFLICT, "watchlist_full");
}

#[sqlx::test(migrations = "../migrations")]
async fn reports_activity_of_others_since_watching(pool: PgPool) {
    let app = TestApp::new(pool);
    let ada = app.sign_in("ada").await;
    let grace = app.sign_in("grace").await;
    let article = app.create_article(&ada, "article").await;
    let unwatched = app.create_article(&ada, "unwatched").await;
    app.publish(&ada, &article, "Before watching").await;
    app.comment(&ada, &article, None).await;
    app.watch(&grace, &article).await;
    assert_eq!(
        app.read(&grace, NOTIFICATIONS).await["notifications"],
        json!([])
    );

    let revision = app.publish(&ada, &article, "Changed").await;
    let comment = app.comment(&ada, &article, None).await;
    let own_comment = app.comment(&grace, &article, None).await;
    let reply = app.comment(&ada, &article, Some(&own_comment)).await;
    app.publish(&grace, &article, "Own change").await;
    app.publish(&ada, &unwatched, "Unwatched").await;
    app.comment(&ada, &unwatched, None).await;

    let page = app.read(&grace, NOTIFICATIONS).await;
    assert_eq!(
        events(&page),
        [
            event("comment_reply", &reply),
            event("article_commented", &comment),
            event("article_changed", &revision),
        ]
    );
    let changed = &page["notifications"][2];
    assert_eq!(changed["revision"]["summary"], "Changed");
    assert_eq!(changed["comment"], Value::Null);
    assert_eq!(changed["actor"]["username"], "ada");
    assert_eq!(changed["actor"]["kind"], "user");
    assert_eq!(changed["article"]["slug"], "article");
    let replied = &page["notifications"][0];
    assert_eq!(replied["comment"]["parent_id"], own_comment.as_str());
    assert_eq!(replied["revision"], Value::Null);
    assert_eq!(app.unread(&grace).await, 3);
    assert_eq!(app.unread(&ada).await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn reports_replies_without_watching(pool: PgPool) {
    let app = TestApp::new(pool);
    let ada = app.sign_in("ada").await;
    let grace = app.sign_in("grace").await;
    let article = app.create_article(&ada, "article").await;
    let comment = app.comment(&grace, &article, None).await;
    app.comment(&grace, &article, Some(&comment)).await;
    let reply = app.comment(&ada, &article, Some(&comment)).await;

    let page = app.read(&grace, NOTIFICATIONS).await;
    assert_eq!(events(&page), [event("comment_reply", &reply)]);
    assert_eq!(
        app.read(&ada, NOTIFICATIONS).await["notifications"],
        json!([])
    );

    app.write(
        Method::DELETE,
        &format!("/api/v1/comments/{reply}"),
        &ada,
        None,
    )
    .await
    .expect(StatusCode::NO_CONTENT);
    assert_eq!(
        app.read(&grace, NOTIFICATIONS).await["notifications"],
        json!([])
    );
    assert_eq!(app.unread(&grace).await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn hides_removed_comments(pool: PgPool) {
    let app = TestApp::new(pool);
    let ada = app.sign_in("ada").await;
    let grace = app.sign_in("grace").await;
    let moderator = app.sign_in("linus").await;
    grant_administrator(&app.pool, "linus").await.unwrap();
    let article = app.create_article(&ada, "article").await;
    app.watch(&grace, &article).await;
    let comment = app.comment(&ada, &article, None).await;
    assert_eq!(app.unread(&grace).await, 1);

    app.write(
        Method::POST,
        &format!("/api/v1/comments/{comment}/removal"),
        &moderator,
        Some(json!({ "erase": false })),
    )
    .await
    .expect(StatusCode::OK);
    assert_eq!(app.unread(&grace).await, 0);
    assert_eq!(
        app.read(&grace, NOTIFICATIONS).await["notifications"],
        json!([])
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn marks_notifications_read_without_going_back(pool: PgPool) {
    let app = TestApp::new(pool);
    let ada = app.sign_in("ada").await;
    let grace = app.sign_in("grace").await;
    let article = app.create_article(&ada, "article").await;
    app.watch(&grace, &article).await;
    let first = app.publish(&ada, &article, "First").await;
    let second = app.publish(&ada, &article, "Second").await;
    let third = app.publish(&ada, &article, "Third").await;

    app.mark_read(&grace, &second)
        .await
        .expect(StatusCode::NO_CONTENT);
    assert_eq!(app.unread(&grace).await, 1);
    app.mark_read(&grace, &first)
        .await
        .expect(StatusCode::NO_CONTENT);
    assert_eq!(app.unread(&grace).await, 1);

    let page = app.read(&grace, NOTIFICATIONS).await;
    let read: Vec<bool> = page["notifications"]
        .as_array()
        .unwrap()
        .iter()
        .map(|event| event["read"].as_bool().unwrap())
        .collect();
    assert_eq!(read, [false, true, true]);
    let unread = app
        .read(&grace, &format!("{NOTIFICATIONS}?unread=true"))
        .await;
    assert_eq!(events(&unread), [event("article_changed", &third)]);

    let page = app.read(&grace, &format!("{NOTIFICATIONS}?limit=2")).await;
    assert_eq!(
        events(&page),
        [
            event("article_changed", &third),
            event("article_changed", &second)
        ]
    );
    let cursor = page["next_cursor"].as_str().unwrap();
    let page = app
        .read(&grace, &format!("{NOTIFICATIONS}?limit=2&cursor={cursor}"))
        .await;
    assert_eq!(events(&page), [event("article_changed", &first)]);
    assert_eq!(page["next_cursor"], Value::Null);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_comments_with_the_identifier_of_a_revision(pool: PgPool) {
    let app = TestApp::new(pool);
    let ada = app.sign_in("ada").await;
    let article = app.create_article(&ada, "article").await;
    let revision = app.publish(&ada, &article, "Changed").await;
    let body = json!([{ "type": "paragraph", "content": [{ "type": "text", "text": "Copied" }] }]);

    app.write(
        Method::POST,
        &format!(
            "/api/v1/articles/{}/discussion/comments",
            article["id"].as_str().unwrap()
        ),
        &ada,
        Some(json!({ "id": revision, "body": body })),
    )
    .await
    .expect_error(StatusCode::CONFLICT, "comment_conflict");
}

#[sqlx::test(migrations = "../migrations")]
async fn orders_events_with_equal_times_and_caps_the_unread_count(pool: PgPool) {
    let app = TestApp::new(pool);
    let ada = app.sign_in("ada").await;
    let grace = app.sign_in("grace").await;
    let article = app.create_article(&ada, "article").await;
    app.watch(&grace, &article).await;
    sqlx::query(
        "INSERT INTO article_comments (id, article_id, author_identity_id, body, created_at)
         SELECT uuidv7(), $1, $2, '[]', now() + interval '1 second'
         FROM generate_series(1, 99)",
    )
    .bind(Uuid::parse_str(article["id"].as_str().unwrap()).unwrap())
    .bind(ada.user_id)
    .execute(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        app.read(&grace, UNREAD_COUNT).await,
        json!({ "unread": 99, "capped": false })
    );

    let mut found = Vec::new();
    let mut path = format!("{NOTIFICATIONS}?limit=40");
    loop {
        let page = app.read(&grace, &path).await;
        found.extend(events(&page));
        let Some(cursor) = page["next_cursor"].as_str() else {
            break;
        };
        path = format!("{NOTIFICATIONS}?limit=40&cursor={cursor}");
    }
    assert_eq!(found.len(), 99);
    assert_eq!(found.iter().collect::<HashSet<_>>().len(), 99);

    app.publish(&ada, &article, "One more").await;
    assert_eq!(
        app.read(&grace, UNREAD_COUNT).await,
        json!({ "unread": 99, "capped": true })
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn forgets_events_after_ninety_days(pool: PgPool) {
    let app = TestApp::new(pool);
    let ada = app.sign_in("ada").await;
    let grace = app.sign_in("grace").await;
    let article = app.create_article(&ada, "article").await;
    app.watch(&grace, &article).await;
    sqlx::query("UPDATE article_watches SET created_at = now() - interval '1 year'")
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO article_comments (id, article_id, author_identity_id, body, created_at)
         SELECT uuidv7(), $1, $2, '[]', now() - age
         FROM unnest(ARRAY[interval '91 days', interval '89 days']) AS age",
    )
    .bind(Uuid::parse_str(article["id"].as_str().unwrap()).unwrap())
    .bind(ada.user_id)
    .execute(&app.pool)
    .await
    .unwrap();

    let page = app.read(&grace, NOTIFICATIONS).await;
    let commented = events(&page)
        .into_iter()
        .filter(|(kind, _)| kind == "article_commented")
        .count();
    assert_eq!(commented, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_the_watchlist_limit_for_parallel_requests(pool: PgPool) {
    let app = TestApp::new(pool);
    let ada = app.sign_in("ada").await;
    let first = app.create_article(&ada, "first").await;
    let second = app.create_article(&ada, "second").await;
    app.fill_watchlist(&ada, MAX_WATCHED_ARTICLES - 1).await;
    let paths = [&first, &second].map(|article| watch_path(article["id"].as_str().unwrap()));

    let (one, other) = tokio::join!(
        app.write(Method::PUT, &paths[0], &ada, None),
        app.write(Method::PUT, &paths[1], &ada, None),
    );
    let mut statuses = [one.status, other.status];
    statuses.sort_unstable();
    assert_eq!(statuses, [StatusCode::NO_CONTENT, StatusCode::CONFLICT]);
    for response in [one, other] {
        assert_eq!(response.headers[CACHE_CONTROL], "no-store");
    }
}
