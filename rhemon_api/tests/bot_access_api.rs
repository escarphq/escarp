// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

#[allow(dead_code)]
#[path = "common/moderation.rs"]
mod moderation;

use std::{net::SocketAddr, num::NonZeroUsize, time::Duration};

use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{
        Method, Request, StatusCode,
        header::{AUTHORIZATION, CONTENT_TYPE, COOKIE, RETRY_AFTER, VARY, WWW_AUTHENTICATE},
    },
};
use http_body_util::BodyExt;
use moderation::{ApiResponse, BOT_RULES_VERSION, Session, TestApp, document, licence, parse_id};
use rhemon_api::{
    accounts::{BotSettings, issue_password_reset_by_operator},
    app::build_router,
    client_ip::TrustedProxies,
    config::{
        ArticleConfig, BotConfig, DraftConfig, EmailVerificationConfig, RegistrationConfig,
        SessionConfig,
    },
    state::AppState,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const GENEROUS_LIMIT: u32 = 10_000;
const BOT_DOCUMENT_WRITES: usize = 4;
const SUMMARY: &str = "Fix a typo";

fn bot_app(pool: PgPool, config: BotConfig) -> TestApp {
    bot_app_with_document_writes(pool, config, BOT_DOCUMENT_WRITES)
}

fn bot_app_with_document_writes(
    pool: PgPool,
    config: BotConfig,
    document_writes: usize,
) -> TestApp {
    let mut app = TestApp::new(pool.clone());
    let sessions = SessionConfig {
        login_rate_limit_requests: GENEROUS_LIMIT,
        login_identifier_limit: GENEROUS_LIMIT,
        ..SessionConfig::default()
    };
    let articles = ArticleConfig {
        creation_limit: GENEROUS_LIMIT,
        publish_limit: GENEROUS_LIMIT,
        document_write_concurrency: NonZeroUsize::new(document_writes).unwrap(),
        ..ArticleConfig::default()
    };
    let state = AppState::new(
        pool,
        &RegistrationConfig::default(),
        &EmailVerificationConfig::default(),
        &sessions,
        &articles,
        TrustedProxies::default(),
        None,
    )
    .with_drafts(&DraftConfig::default())
    .with_bots(
        BotSettings::new(&config, NonZeroUsize::new(document_writes).unwrap())
            .with_rules_version(Some(BOT_RULES_VERSION)),
    );
    app.router = build_router(state);
    app
}

fn without_cooldown() -> BotConfig {
    BotConfig {
        article_cooldown: Duration::ZERO,
        ..BotConfig::default()
    }
}

async fn send(app: &TestApp, request: Request<Body>) -> ApiResponse {
    let mut request = request;
    let peer = SocketAddr::new("192.0.2.10".parse().unwrap(), 50_000);
    request.extensions_mut().insert(ConnectInfo(peer));
    let response = app.router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    ApiResponse {
        status,
        headers,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    }
}

async fn as_bot(
    app: &TestApp,
    method: Method,
    path: &str,
    token: &str,
    body: Value,
) -> ApiResponse {
    let builder = Request::builder()
        .method(method)
        .uri(path)
        .header(AUTHORIZATION, format!("Bearer {token}"));
    let request = if body.is_null() {
        builder.body(Body::empty()).unwrap()
    } else {
        builder
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    };
    send(app, request).await
}

async fn read_as_bot(app: &TestApp, path: &str, token: &str) -> ApiResponse {
    as_bot(app, Method::GET, path, token, Value::Null).await
}

async fn new_bot(app: &TestApp, owner: &Session, username: &str) -> Uuid {
    let created = app
        .write(
            Method::POST,
            "/api/v1/bots",
            owner,
            json!({
                "username": username,
                "description": "Fixes common spelling mistakes.",
                "rules": { "version": BOT_RULES_VERSION }
            }),
        )
        .await
        .expect(StatusCode::CREATED);
    parse_id(&created.body["bot"]["id"])
}

async fn grant(app: &TestApp, bot: Uuid, capability: &str) {
    sqlx::query(
        "INSERT INTO bot_capability_grants (id, bot_id, capability, granted_by)
         VALUES ($1, $2, $3, gen_random_uuid())",
    )
    .bind(Uuid::now_v7())
    .bind(bot)
    .bind(capability)
    .execute(&app.pool)
    .await
    .unwrap();
}

fn token_secret() -> String {
    let body = format!("rbt_{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let checksum = format!("{:08x}", crc32fast::hash(body.as_bytes()));
    format!("{body}{checksum}")
}

const DAY_SECONDS: f64 = 24.0 * 60.0 * 60.0;

async fn seed_token(app: &TestApp, owner: &Session, bot: Uuid, scopes: &[&str]) -> String {
    seed_token_expiring(app, owner, bot, scopes, 0.0, DAY_SECONDS).await
}

async fn seed_token_expiring(
    app: &TestApp,
    owner: &Session,
    bot: Uuid,
    scopes: &[&str],
    created_seconds_ago: f64,
    expires_in_seconds: f64,
) -> String {
    let secret = token_secret();
    sqlx::query(
        "INSERT INTO bot_tokens
             (id, bot_id, name, token_hash, last_four, scopes, created_by, created_at, expires_at)
         VALUES ($1, $2, 'ci', $3, $4, $5, $6, now() - make_interval(secs => $7),
                 now() + make_interval(secs => $8))",
    )
    .bind(Uuid::now_v7())
    .bind(bot)
    .bind(Sha256::digest(secret.as_bytes()).to_vec())
    .bind(&secret[secret.len() - 4..])
    .bind(scopes)
    .bind(owner.user_id)
    .bind(created_seconds_ago)
    .bind(expires_in_seconds)
    .execute(&app.pool)
    .await
    .unwrap();
    secret
}

async fn writing_bot(app: &TestApp, owner: &Session, username: &str) -> (Uuid, String) {
    let bot = new_bot(app, owner, username).await;
    grant(app, bot, "articles.create").await;
    grant(app, bot, "articles.edit").await;
    let token = seed_token(app, owner, bot, &["articles.create", "articles.edit"]).await;
    (bot, token)
}

struct Article {
    id: Uuid,
    head: Uuid,
}

async fn publish_article(app: &TestApp, author: &Session) -> Article {
    let created = app
        .write(
            Method::POST,
            "/api/v1/articles",
            author,
            json!({
                "slug": format!("article-{}", Uuid::now_v7().simple()),
                "language": "en",
                "document": document("article", "First"),
                "licence": licence()
            }),
        )
        .await
        .expect(StatusCode::CREATED);
    Article {
        id: parse_id(&created.body["id"]),
        head: parse_id(&created.body["revision"]["id"]),
    }
}

fn revision_body(base: Uuid, summary: &str) -> Value {
    json!({
        "base_revision_id": base,
        "summary": summary,
        "document": document("article", "Second"),
        "licence": licence()
    })
}

async fn edit_as_bot(app: &TestApp, token: &str, article: &Article) -> ApiResponse {
    as_bot(
        app,
        Method::POST,
        &format!("/api/v1/articles/{}/revisions", article.id),
        token,
        revision_body(article.head, SUMMARY),
    )
    .await
}

async fn revision_count(app: &TestApp, author: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM article_revisions WHERE author_identity_id = $1")
        .bind(author)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn bots_read_public_content_and_introspect(pool: PgPool) {
    let app = bot_app(pool, BotConfig::default());
    let jane = app.sign_in("jane").await;
    let article = publish_article(&app, &jane).await;
    let bot = new_bot(&app, &jane, "readerbot").await;
    let token = seed_token(&app, &jane, bot, &["articles.edit"]).await;

    let read = read_as_bot(&app, &format!("/api/v1/articles/{}", article.id), &token)
        .await
        .expect(StatusCode::OK);
    assert_eq!(read.headers["ratelimit-limit"], "300");
    assert_eq!(read.headers["ratelimit-remaining"], "299");
    assert!(read.headers.contains_key("ratelimit-reset"));
    let searched = read_as_bot(&app, "/api/v1/articles", &token)
        .await
        .expect(StatusCode::OK);
    assert_eq!(searched.headers["ratelimit-remaining"], "298");
    let generation = read_as_bot(
        &app,
        &format!("/api/v1/articles/{}/redaction-generation", article.id),
        &token,
    )
    .await
    .expect(StatusCode::OK);
    assert_eq!(generation.body["redaction_generation"], 0);
    assert_eq!(generation.headers["cache-control"], "private, no-store");

    let introspected = read_as_bot(&app, "/api/v1/bot", &token)
        .await
        .expect(StatusCode::OK);
    assert_eq!(introspected.body["bot"]["id"], json!(bot));
    assert_eq!(introspected.body["bot"]["username"], "readerbot");
    assert_eq!(introspected.body["bot"]["state"], "active");
    assert_eq!(introspected.body["bot"]["capabilities"], json!([]));
    assert_eq!(
        introspected.body["limits"]["publishing"]["article_cooldown_seconds"],
        600
    );
    assert!(
        introspected.headers["cache-control"]
            .to_str()
            .unwrap()
            .contains("no-store")
    );
    let used: Option<String> =
        sqlx::query_scalar("SELECT last_used_at::text FROM bot_tokens WHERE bot_id = $1")
            .bind(bot)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert!(used.is_some());

    grant(&app, bot, "articles.edit").await;
    let granted = read_as_bot(&app, "/api/v1/bot", &token)
        .await
        .expect(StatusCode::OK);
    assert_eq!(
        granted.body["bot"]["capabilities"],
        json!(["articles.edit"])
    );
    app.read("/api/v1/bot", None)
        .await
        .expect_error(StatusCode::UNAUTHORIZED, "invalid_token");
    app.read(
        &format!("/api/v1/articles/{}/redaction-generation", article.id),
        None,
    )
    .await
    .expect_error(StatusCode::UNAUTHORIZED, "unauthenticated");
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_bot_requests_per_bot_owner_and_search(pool: PgPool) {
    let app = bot_app(pool, BotConfig::default());
    let jane = app.sign_in("jane").await;
    let article = publish_article(&app, &jane).await;
    let first = new_bot(&app, &jane, "firstbot").await;
    let first = seed_token(&app, &jane, first, &[]).await;
    let second = new_bot(&app, &jane, "secondbot").await;
    let second = seed_token(&app, &jane, second, &[]).await;
    let third = new_bot(&app, &jane, "thirdbot").await;
    let third = seed_token(&app, &jane, third, &[]).await;

    let head = send(
        &app,
        Request::builder()
            .method(Method::HEAD)
            .uri(format!("/api/v1/articles/{}", article.id))
            .header(AUTHORIZATION, format!("Bearer {first}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await
    .expect(StatusCode::OK);
    assert!(
        head.headers
            .get_all(VARY)
            .iter()
            .any(|value| value.to_str().unwrap().contains("authorization"))
    );
    for _ in 1..300 {
        read_as_bot(&app, "/api/v1/auth/session", &first)
            .await
            .expect_error(StatusCode::FORBIDDEN, "bot_not_permitted");
    }
    let limited = read_as_bot(&app, "/api/v1/articles", &first)
        .await
        .expect_error(StatusCode::TOO_MANY_REQUESTS, "rate_limited");
    assert!(limited.headers.contains_key(RETRY_AFTER));

    for _ in 0..300 {
        read_as_bot(&app, "/api/v1/articles", &second)
            .await
            .expect(StatusCode::OK);
    }
    read_as_bot(&app, "/api/v1/articles", &third)
        .await
        .expect_error(StatusCode::TOO_MANY_REQUESTS, "rate_limited");

    let john = app.sign_in("john").await;
    let searcher = new_bot(&app, &john, "searchbot").await;
    let searcher = seed_token(&app, &john, searcher, &[]).await;
    for _ in 0..60 {
        let searched = read_as_bot(&app, "/api/v1/search?q=first", &searcher).await;
        assert_ne!(searched.status, StatusCode::TOO_MANY_REQUESTS);
    }
    read_as_bot(&app, "/api/v1/search?q=first", &searcher)
        .await
        .expect_error(StatusCode::TOO_MANY_REQUESTS, "rate_limited");
    let read = read_as_bot(&app, "/api/v1/articles", &searcher)
        .await
        .expect(StatusCode::OK);
    assert_eq!(read.headers["ratelimit-remaining"], "238");
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_and_ambiguous_credentials(pool: PgPool) {
    let app = bot_app(pool, BotConfig::default());
    let jane = app.sign_in("jane").await;
    let bot = new_bot(&app, &jane, "readerbot").await;
    let token = seed_token(&app, &jane, bot, &[]).await;

    let mut altered = token.clone().into_bytes();
    altered[20] = if altered[20] == b'a' { b'b' } else { b'a' };
    let altered = String::from_utf8(altered).unwrap();
    for presented in [
        token_secret(),
        altered,
        "rbt_short".to_owned(),
        String::new(),
    ] {
        let rejected = read_as_bot(&app, "/api/v1/articles", &presented)
            .await
            .expect_error(StatusCode::UNAUTHORIZED, "invalid_token");
        assert_eq!(
            rejected.headers[WWW_AUTHENTICATE],
            "Bearer error=\"invalid_token\""
        );
        assert!(!rejected.body.to_string().contains("rbt_"));
    }
    let basic = Request::builder()
        .uri("/api/v1/articles")
        .header(AUTHORIZATION, format!("Basic {token}"))
        .body(Body::empty())
        .unwrap();
    send(&app, basic).await.expect(StatusCode::OK);
    let basic_with_session = Request::builder()
        .uri("/api/v1/auth/session")
        .header(AUTHORIZATION, "Basic c3RhZ2luZzpzZWNyZXQ=")
        .header(COOKIE, &jane.cookie)
        .body(Body::empty())
        .unwrap();
    send(&app, basic_with_session).await.expect(StatusCode::OK);
    let basic_with_bearer = Request::builder()
        .uri("/api/v1/articles")
        .header(AUTHORIZATION, "Basic c3RhZ2luZzpzZWNyZXQ=")
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    send(&app, basic_with_bearer)
        .await
        .expect_error(StatusCode::BAD_REQUEST, "ambiguous_credentials");

    let both = Request::builder()
        .uri("/api/v1/articles")
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .header(COOKIE, &jane.cookie)
        .body(Body::empty())
        .unwrap();
    send(&app, both)
        .await
        .expect_error(StatusCode::BAD_REQUEST, "ambiguous_credentials");
    let twice = Request::builder()
        .uri("/api/v1/articles")
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    send(&app, twice)
        .await
        .expect_error(StatusCode::BAD_REQUEST, "ambiguous_credentials");
    let in_query = Request::builder()
        .uri(format!("/api/v1/bot?access_token={token}"))
        .body(Body::empty())
        .unwrap();
    send(&app, in_query)
        .await
        .expect_error(StatusCode::UNAUTHORIZED, "invalid_token");
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_rejected_tokens_per_client(pool: PgPool) {
    let app = bot_app(pool, BotConfig::default());
    let jane = app.sign_in("jane").await;
    let bot = new_bot(&app, &jane, "readerbot").await;
    let token = seed_token(&app, &jane, bot, &[]).await;

    for _ in 0..30 {
        read_as_bot(&app, "/api/v1/articles", &token_secret())
            .await
            .expect_error(StatusCode::UNAUTHORIZED, "invalid_token");
    }
    let limited = read_as_bot(&app, "/api/v1/articles", &token)
        .await
        .expect_error(StatusCode::TOO_MANY_REQUESTS, "rate_limited");
    assert!(limited.headers.contains_key(RETRY_AFTER));
}

#[sqlx::test(migrations = "../migrations")]
async fn bots_reach_only_allowlisted_endpoints(pool: PgPool) {
    let app = bot_app(pool, BotConfig::default());
    let jane = app.sign_in("jane").await;
    app.hold(
        &jane,
        &["roles.manage", "audit_log.read", "articles.protect"],
    )
    .await;
    let article = publish_article(&app, &jane).await;
    let (bot, token) = writing_bot(&app, &jane, "typobot").await;

    for (method, path) in [
        (Method::GET, "/api/v1/auth/session".to_owned()),
        (Method::GET, "/api/v1/account/bots".to_owned()),
        (Method::GET, format!("/api/v1/bots/{bot}")),
        (Method::POST, format!("/api/v1/bots/{bot}/tokens")),
        (Method::GET, "/api/v1/roles".to_owned()),
        (Method::GET, "/api/v1/audit-log".to_owned()),
        (Method::GET, "/api/v1/drafts".to_owned()),
        (Method::GET, "/api/v1/account/export".to_owned()),
        (
            Method::PUT,
            format!("/api/v1/articles/{}/protection", article.id),
        ),
        (
            Method::POST,
            format!(
                "/api/v1/articles/{}/revisions/{}/restore",
                article.id, article.head
            ),
        ),
        (Method::PUT, format!("/api/v1/articles/{}/slug", article.id)),
        (Method::OPTIONS, "/api/v1/articles".to_owned()),
        (Method::GET, "/api/v1/unknown".to_owned()),
        (Method::DELETE, format!("/api/v1/media/{}", Uuid::now_v7())),
    ] {
        as_bot(&app, method.clone(), &path, &token, json!({}))
            .await
            .expect_error(StatusCode::FORBIDDEN, "bot_not_permitted");
    }
    assert_eq!(revision_count(&app, bot).await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn revoked_expired_and_inactive_tokens_lose_access(pool: PgPool) {
    let app = bot_app(pool, BotConfig::default());
    let jane = app.sign_in("jane").await;
    let bot = new_bot(&app, &jane, "readerbot").await;
    let expired = seed_token_expiring(&app, &jane, bot, &[], DAY_SECONDS, -60.0).await;
    read_as_bot(&app, "/api/v1/articles", &expired)
        .await
        .expect_error(StatusCode::UNAUTHORIZED, "invalid_token");

    let token = seed_token(&app, &jane, bot, &[]).await;
    read_as_bot(&app, "/api/v1/articles", &token)
        .await
        .expect(StatusCode::OK);
    let pause = format!("/api/v1/bots/{bot}/pause");
    app.write(Method::PUT, &pause, &jane, Value::Null)
        .await
        .expect(StatusCode::OK);
    read_as_bot(&app, "/api/v1/articles", &token)
        .await
        .expect_error(StatusCode::FORBIDDEN, "bot_inactive");
    app.write(Method::DELETE, &pause, &jane, Value::Null)
        .await
        .expect(StatusCode::OK);
    read_as_bot(&app, "/api/v1/articles", &token)
        .await
        .expect(StatusCode::OK);

    app.write(
        Method::DELETE,
        &format!("/api/v1/bots/{bot}/tokens"),
        &jane,
        Value::Null,
    )
    .await
    .expect(StatusCode::OK);
    read_as_bot(&app, "/api/v1/articles", &token)
        .await
        .expect_error(StatusCode::UNAUTHORIZED, "invalid_token");

    let disabled = seed_token(&app, &jane, bot, &[]).await;
    sqlx::query(
        "UPDATE bots SET disabled_at = now(), disabled_by = gen_random_uuid(),
                disabled_reason = 'Spam' WHERE id = $1",
    )
    .bind(bot)
    .execute(&app.pool)
    .await
    .unwrap();
    read_as_bot(&app, "/api/v1/articles", &disabled)
        .await
        .expect_error(StatusCode::FORBIDDEN, "bot_inactive");
}

#[sqlx::test(migrations = "../migrations")]
async fn a_password_reset_ends_bot_access(pool: PgPool) {
    let app = bot_app(pool, BotConfig::default());
    let jane = app.sign_in("jane").await;
    let bot = new_bot(&app, &jane, "readerbot").await;
    let token = seed_token(&app, &jane, bot, &[]).await;
    read_as_bot(&app, "/api/v1/articles", &token)
        .await
        .expect(StatusCode::OK);

    issue_password_reset_by_operator(&app.pool, "jane", "https://rhemon.test")
        .await
        .unwrap();

    read_as_bot(&app, "/api/v1/articles", &token)
        .await
        .expect_error(StatusCode::UNAUTHORIZED, "invalid_token");
}

#[sqlx::test(migrations = "../migrations")]
async fn bots_write_only_with_grant_scope_consent_and_summary(pool: PgPool) {
    let app = bot_app(pool, without_cooldown());
    let jane = app.sign_in("jane").await;
    let bot = new_bot(&app, &jane, "typobot").await;
    let token = seed_token(&app, &jane, bot, &["articles.edit"]).await;
    let unscoped = seed_token(&app, &jane, bot, &[]).await;
    let mut article = publish_article(&app, &jane).await;

    edit_as_bot(&app, &token, &article)
        .await
        .expect_error(StatusCode::FORBIDDEN, "missing_capability");
    grant(&app, bot, "articles.edit").await;
    edit_as_bot(&app, &unscoped, &article)
        .await
        .expect_error(StatusCode::FORBIDDEN, "missing_capability");
    as_bot(
        &app,
        Method::POST,
        "/api/v1/articles",
        &token,
        json!({
            "slug": "made-by-a-bot",
            "language": "en",
            "summary": SUMMARY,
            "document": document("article", "Bot"),
            "licence": licence()
        }),
    )
    .await
    .expect_error(StatusCode::FORBIDDEN, "missing_capability");

    as_bot(
        &app,
        Method::POST,
        &format!("/api/v1/articles/{}/revisions", article.id),
        &token,
        revision_body(article.head, " "),
    )
    .await
    .expect_error(StatusCode::BAD_REQUEST, "summary_required");
    let mut unlicensed = revision_body(article.head, SUMMARY);
    unlicensed.as_object_mut().unwrap().remove("licence");
    as_bot(
        &app,
        Method::POST,
        &format!("/api/v1/articles/{}/revisions", article.id),
        &token,
        unlicensed,
    )
    .await
    .expect_error(StatusCode::CONFLICT, "licence_consent_required");

    let published = edit_as_bot(&app, &token, &article)
        .await
        .expect(StatusCode::CREATED);
    assert_eq!(published.body["revision"]["author"]["username"], "typobot");
    assert_eq!(published.body["revision"]["summary"], SUMMARY);
    article.head = parse_id(&published.body["revision"]["id"]);
    let consents: Vec<Uuid> = sqlx::query_scalar(
        "SELECT account_id FROM article_licence_consents WHERE article_id = $1 ORDER BY id",
    )
    .bind(article.id)
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(consents, vec![jane.id(), bot]);

    edit_as_bot(&app, &token, &article)
        .await
        .expect(StatusCode::CREATED);
}

#[sqlx::test(migrations = "../migrations")]
async fn bots_need_the_owner_to_confirm_the_current_terms(pool: PgPool) {
    let app = bot_app(pool, without_cooldown());
    let jane = app.sign_in("jane").await;
    let erin = app.sign_in("erin").await;
    let article = publish_article(&app, &erin).await;
    let (_, token) = writing_bot(&app, &jane, "typobot").await;

    edit_as_bot(&app, &token, &article)
        .await
        .expect_error(StatusCode::FORBIDDEN, "owner_consent_required");
    publish_article(&app, &jane).await;
    edit_as_bot(&app, &token, &article)
        .await
        .expect(StatusCode::CREATED);
}

#[sqlx::test(migrations = "../migrations")]
async fn bots_create_articles_with_the_capability(pool: PgPool) {
    let app = bot_app(pool, without_cooldown());
    let jane = app.sign_in("jane").await;
    publish_article(&app, &jane).await;
    let (bot, token) = writing_bot(&app, &jane, "creatorbot").await;

    let created = as_bot(
        &app,
        Method::POST,
        "/api/v1/articles",
        &token,
        json!({
            "slug": "made-by-a-bot",
            "language": "en",
            "summary": "Create a stub",
            "document": document("article", "Bot"),
            "licence": licence()
        }),
    )
    .await
    .expect(StatusCode::CREATED);
    assert_eq!(created.body["revision"]["author"]["username"], "creatorbot");
    assert_eq!(revision_count(&app, bot).await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn bots_leave_a_single_document_write_to_people(pool: PgPool) {
    let app = bot_app_with_document_writes(pool, without_cooldown(), 1);
    let jane = app.sign_in("jane").await;
    let article = publish_article(&app, &jane).await;
    let (bot, token) = writing_bot(&app, &jane, "typobot").await;

    let rejected = edit_as_bot(&app, &token, &article)
        .await
        .expect_error(StatusCode::SERVICE_UNAVAILABLE, "bot_writes_unavailable");
    assert!(rejected.headers.get(RETRY_AFTER).is_none());
    assert_eq!(revision_count(&app, bot).await, 0);

    app.write(
        Method::POST,
        &format!("/api/v1/articles/{}/revisions", article.id),
        &jane,
        revision_body(article.head, SUMMARY),
    )
    .await
    .expect(StatusCode::CREATED);
}

#[sqlx::test(migrations = "../migrations")]
async fn bots_cannot_edit_protected_articles(pool: PgPool) {
    let app = bot_app(pool, without_cooldown());
    let jane = app.sign_in("jane").await;
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["articles.protect", "articles.edit_protected"])
        .await;
    let article = publish_article(&app, &jane).await;
    let (bot, token) = writing_bot(&app, &jane, "typobot").await;
    app.write(
        Method::PUT,
        &format!("/api/v1/articles/{}/protection", article.id),
        &mona,
        json!({ "reason": "Edit war", "internal_note": "Note", "expires_at": "2199-01-31T12:00:00Z" }),
    )
    .await
    .expect(StatusCode::OK);

    edit_as_bot(&app, &token, &article)
        .await
        .expect_error(StatusCode::FORBIDDEN, "article_protected");
    assert_eq!(revision_count(&app, bot).await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn restrictions_of_owner_or_bot_stop_writes(pool: PgPool) {
    let app = bot_app(pool, without_cooldown());
    let jane = app.sign_in("jane").await;
    let article = publish_article(&app, &jane).await;
    let (bot, token) = writing_bot(&app, &jane, "typobot").await;

    for restricted in [jane.id(), bot] {
        let restriction = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO account_restrictions (id, identity_id, reason, created_by)
             VALUES ($1, $2, 'Vandalism', gen_random_uuid())",
        )
        .bind(restriction)
        .bind(restricted)
        .execute(&app.pool)
        .await
        .unwrap();
        edit_as_bot(&app, &token, &article)
            .await
            .expect_error(StatusCode::FORBIDDEN, "account_restricted");
        read_as_bot(&app, "/api/v1/articles", &token)
            .await
            .expect(StatusCode::OK);
        sqlx::query(
            "UPDATE account_restrictions
             SET ended_at = now(), ended_by = gen_random_uuid(), end_note = 'Lifted'
             WHERE id = $1",
        )
        .bind(restriction)
        .execute(&app.pool)
        .await
        .unwrap();
    }
    edit_as_bot(&app, &token, &article)
        .await
        .expect(StatusCode::CREATED);
}

#[sqlx::test(migrations = "../migrations")]
async fn private_instances_admit_bots_through_their_owner(pool: PgPool) {
    let app = bot_app(pool, BotConfig::default());
    let jane = app.sign_in("jane").await;
    let bot = new_bot(&app, &jane, "readerbot").await;
    let token = seed_token(&app, &jane, bot, &[]).await;
    sqlx::query("UPDATE instance_settings SET access = 'private'")
        .execute(&app.pool)
        .await
        .unwrap();

    read_as_bot(&app, "/api/v1/articles", &token)
        .await
        .expect_error(StatusCode::FORBIDDEN, "instance_access_required");
    assert!(
        sqlx::query(
            "INSERT INTO instance_admissions (identity_id, source) VALUES ($1, 'command_line')",
        )
        .bind(bot)
        .execute(&app.pool)
        .await
        .is_err()
    );

    sqlx::query(
        "INSERT INTO instance_admissions (identity_id, source) VALUES ($1, 'command_line')",
    )
    .bind(jane.id())
    .execute(&app.pool)
    .await
    .unwrap();
    read_as_bot(&app, "/api/v1/articles", &token)
        .await
        .expect(StatusCode::OK);
    sqlx::query("DELETE FROM instance_admissions WHERE identity_id = $1")
        .bind(jane.id())
        .execute(&app.pool)
        .await
        .unwrap();
    read_as_bot(&app, "/api/v1/articles", &token)
        .await
        .expect_error(StatusCode::FORBIDDEN, "instance_access_required");
}

#[sqlx::test(migrations = "../migrations")]
async fn all_bots_of_an_owner_share_one_budget(pool: PgPool) {
    let config = BotConfig {
        publish_limit: 1,
        ..without_cooldown()
    };
    let app = bot_app(pool, config);
    let jane = app.sign_in("jane").await;
    let articles = [
        publish_article(&app, &jane).await,
        publish_article(&app, &jane).await,
        publish_article(&app, &jane).await,
        publish_article(&app, &jane).await,
    ];
    let (first, first_token) = writing_bot(&app, &jane, "firstbot").await;
    let (second, second_token) = writing_bot(&app, &jane, "secondbot").await;

    let (a, b) = tokio::join!(
        edit_as_bot(&app, &first_token, &articles[0]),
        edit_as_bot(&app, &second_token, &articles[1]),
    );
    let mut statuses = [a.status, b.status];
    statuses.sort();
    assert_eq!(
        statuses,
        [StatusCode::CREATED, StatusCode::TOO_MANY_REQUESTS]
    );
    for response in [a, b] {
        if response.status != StatusCode::CREATED {
            response.expect_error(StatusCode::TOO_MANY_REQUESTS, "rate_limited");
        }
    }
    let other_token = seed_token(&app, &jane, first, &["articles.edit"]).await;
    edit_as_bot(&app, &other_token, &articles[2])
        .await
        .expect_error(StatusCode::TOO_MANY_REQUESTS, "rate_limited");

    app.write(
        Method::POST,
        &format!("/api/v1/bots/{first}/retire"),
        &jane,
        Value::Null,
    )
    .await
    .expect(StatusCode::OK);
    let (third, third_token) = writing_bot(&app, &jane, "thirdbot").await;
    edit_as_bot(&app, &third_token, &articles[3])
        .await
        .expect_error(StatusCode::TOO_MANY_REQUESTS, "rate_limited");
    assert_eq!(
        revision_count(&app, first).await
            + revision_count(&app, second).await
            + revision_count(&app, third).await,
        1
    );

    app.write(
        Method::POST,
        &format!("/api/v1/articles/{}/revisions", articles[3].id),
        &jane,
        revision_body(articles[3].head, "By hand"),
    )
    .await
    .expect(StatusCode::CREATED);
}

#[sqlx::test(migrations = "../migrations")]
async fn bots_of_one_owner_wait_before_editing_the_same_article_again(pool: PgPool) {
    let app = bot_app(pool, BotConfig::default());
    let jane = app.sign_in("jane").await;
    let mut article = publish_article(&app, &jane).await;
    let other = publish_article(&app, &jane).await;
    let (_, first_token) = writing_bot(&app, &jane, "firstbot").await;
    let (_, second_token) = writing_bot(&app, &jane, "secondbot").await;

    let published = edit_as_bot(&app, &first_token, &article)
        .await
        .expect(StatusCode::CREATED);
    article.head = parse_id(&published.body["revision"]["id"]);
    let cooled = edit_as_bot(&app, &second_token, &article)
        .await
        .expect_error(StatusCode::TOO_MANY_REQUESTS, "article_cooldown");
    let retry_after: u64 = cooled.headers[RETRY_AFTER]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!((590..=600).contains(&retry_after), "{retry_after}");
    edit_as_bot(&app, &second_token, &other)
        .await
        .expect(StatusCode::CREATED);

    let own = app
        .write(
            Method::POST,
            &format!("/api/v1/articles/{}/revisions", article.id),
            &jane,
            revision_body(article.head, "By hand"),
        )
        .await
        .expect(StatusCode::CREATED);
    article.head = parse_id(&own.body["revision"]["id"]);
    edit_as_bot(&app, &first_token, &article)
        .await
        .expect_error(StatusCode::TOO_MANY_REQUESTS, "article_cooldown");
}

#[sqlx::test(migrations = "../migrations")]
async fn revocations_during_a_publication_are_never_lost(pool: PgPool) {
    let app = bot_app(pool, without_cooldown());
    let jane = app.sign_in("jane").await;
    let article = publish_article(&app, &jane).await;
    let (bot, token) = writing_bot(&app, &jane, "typobot").await;
    read_as_bot(&app, "/api/v1/bot", &token)
        .await
        .expect(StatusCode::OK);

    for (revocation, code, status) in [
        (
            "UPDATE bot_capability_grants SET ended_at = now() WHERE bot_id = $1",
            "missing_capability",
            StatusCode::FORBIDDEN,
        ),
        (
            "UPDATE bots SET paused_at = now() WHERE id = $1",
            "bot_inactive",
            StatusCode::FORBIDDEN,
        ),
        (
            "UPDATE bots SET rules_version = '1' WHERE id = $1",
            "bot_rules_outdated",
            StatusCode::FORBIDDEN,
        ),
        (
            "UPDATE bot_tokens SET revoked_at = now(), revocation_reason = 'owner'
             WHERE bot_id = $1",
            "invalid_token",
            StatusCode::UNAUTHORIZED,
        ),
    ] {
        let mut moderation = app.pool.begin().await.unwrap();
        sqlx::query("SELECT 1 FROM bots WHERE id = $1 FOR UPDATE")
            .bind(bot)
            .execute(&mut *moderation)
            .await
            .unwrap();
        let (published, ()) = tokio::join!(edit_as_bot(&app, &token, &article), async {
            app.wait_for_lock_waiters(1).await;
            sqlx::query(revocation)
                .bind(bot)
                .execute(&mut *moderation)
                .await
                .unwrap();
            moderation.commit().await.unwrap();
        });
        published.expect_error(status, code);
        if code == "missing_capability" {
            grant(&app, bot, "articles.edit").await;
        }
        if code == "bot_inactive" {
            sqlx::query("UPDATE bots SET paused_at = NULL WHERE id = $1")
                .bind(bot)
                .execute(&app.pool)
                .await
                .unwrap();
        }
        if code == "bot_rules_outdated" {
            sqlx::query("UPDATE bots SET rules_version = $2 WHERE id = $1")
                .bind(bot)
                .bind(BOT_RULES_VERSION)
                .execute(&app.pool)
                .await
                .unwrap();
        }
    }
    assert_eq!(revision_count(&app, bot).await, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn retired_bots_keep_their_contributions(pool: PgPool) {
    let app = bot_app(pool, without_cooldown());
    let jane = app.sign_in("jane").await;
    let article = publish_article(&app, &jane).await;
    let (bot, token) = writing_bot(&app, &jane, "typobot").await;
    let published = edit_as_bot(&app, &token, &article)
        .await
        .expect(StatusCode::CREATED);
    let revision = parse_id(&published.body["revision"]["id"]);

    app.write(
        Method::POST,
        &format!("/api/v1/bots/{bot}/retire"),
        &jane,
        Value::Null,
    )
    .await
    .expect(StatusCode::OK);
    read_as_bot(&app, "/api/v1/articles", &token)
        .await
        .expect_error(StatusCode::UNAUTHORIZED, "invalid_token");

    let shown = app
        .read(
            &format!("/api/v1/articles/{}/revisions/{revision}", article.id),
            None,
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(shown.body["revision"]["author"]["username"], "typobot");
    let profile = app
        .read("/api/v1/users/typobot", None)
        .await
        .expect(StatusCode::OK);
    assert_eq!(profile.body["user"]["bot"]["state"], "retired");
    assert_eq!(profile.body["user"]["bot"]["owner"]["username"], "jane");
    let contributions = app
        .read("/api/v1/users/typobot/contributions", None)
        .await
        .expect(StatusCode::OK);
    assert_eq!(
        contributions.body["changes"][0]["article"]["id"],
        json!(article.id)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn revisions_and_changes_tell_bots_from_users(pool: PgPool) {
    let app = bot_app(pool, without_cooldown());
    let jane = app.sign_in("jane").await;
    let article = publish_article(&app, &jane).await;
    let (_, token) = writing_bot(&app, &jane, "typobot").await;
    let published = edit_as_bot(&app, &token, &article)
        .await
        .expect(StatusCode::CREATED);
    let revision = parse_id(&published.body["revision"]["id"]);
    assert_eq!(published.body["revision"]["author"]["kind"], "bot");

    let shown = app
        .read(
            &format!("/api/v1/articles/{}/revisions/{revision}", article.id),
            None,
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(shown.body["revision"]["author"]["kind"], "bot");
    let revisions = app
        .read(&format!("/api/v1/articles/{}/revisions", article.id), None)
        .await
        .expect(StatusCode::OK);
    let kinds: Vec<(&str, &str)> = revisions.body["revisions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|revision| {
            (
                revision["author"]["username"].as_str().unwrap(),
                revision["author"]["kind"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(kinds, vec![("typobot", "bot"), ("jane", "user")]);

    let changes = app
        .read("/api/v1/changes", None)
        .await
        .expect(StatusCode::OK);
    let actors: Vec<(&str, &str)> = changes.body["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|change| {
            (
                change["actor"]["username"].as_str().unwrap(),
                change["actor"]["kind"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(actors, vec![("typobot", "bot"), ("jane", "user")]);

    let contributions = app
        .read("/api/v1/users/typobot/contributions", None)
        .await
        .expect(StatusCode::OK);
    assert_eq!(contributions.body["changes"][0]["actor"]["kind"], "bot");
}

#[sqlx::test(migrations = "../migrations")]
async fn the_change_feed_can_exclude_bots(pool: PgPool) {
    let app = bot_app(pool, without_cooldown());
    let jane = app.sign_in("jane").await;
    let article = publish_article(&app, &jane).await;
    let (_, token) = writing_bot(&app, &jane, "typobot").await;
    let first = edit_as_bot(&app, &token, &article)
        .await
        .expect(StatusCode::CREATED);
    let head = Article {
        id: article.id,
        head: parse_id(&first.body["revision"]["id"]),
    };
    let second = edit_as_bot(&app, &token, &head)
        .await
        .expect(StatusCode::CREATED);
    let head = Article {
        id: article.id,
        head: parse_id(&second.body["revision"]["id"]),
    };
    let human = app
        .write(
            Method::POST,
            &format!("/api/v1/articles/{}/revisions", head.id),
            &jane,
            revision_body(head.head, "Human edit"),
        )
        .await
        .expect(StatusCode::CREATED);
    let human = parse_id(&human.body["revision"]["id"]);

    let everything = app
        .read("/api/v1/changes?bots=include", None)
        .await
        .expect(StatusCode::OK);
    assert_eq!(everything.body["changes"].as_array().unwrap().len(), 4);

    let first_page = app
        .read("/api/v1/changes?bots=exclude&limit=1", None)
        .await
        .expect(StatusCode::OK);
    let changes = first_page.body["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0]["revision"]["id"], json!(human));
    assert_eq!(changes[0]["actor"]["kind"], "user");
    let cursor = first_page.body["next_cursor"].as_str().unwrap();

    let second_page = app
        .read(
            &format!("/api/v1/changes?bots=exclude&limit=1&cursor={cursor}"),
            None,
        )
        .await
        .expect(StatusCode::OK);
    let changes = second_page.body["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0]["revision"]["parent_id"], Value::Null);
    assert_eq!(second_page.body["next_cursor"], Value::Null);

    for query in ["bots=", "bots=only"] {
        app.read(&format!("/api/v1/changes?{query}"), None)
            .await
            .expect_error(StatusCode::BAD_REQUEST, "invalid_query");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn bots_without_current_rules_read_but_never_write(pool: PgPool) {
    let app = bot_app(pool, without_cooldown());
    let jane = app.sign_in("jane").await;
    let article = publish_article(&app, &jane).await;
    let (bot, token) = writing_bot(&app, &jane, "typobot").await;
    sqlx::query("UPDATE bots SET rules_version = '1' WHERE id = $1")
        .bind(bot)
        .execute(&app.pool)
        .await
        .unwrap();

    let introspected = read_as_bot(&app, "/api/v1/bot", &token)
        .await
        .expect(StatusCode::OK);
    assert_eq!(introspected.body["bot"]["rules_accepted"], false);
    read_as_bot(&app, &format!("/api/v1/articles/{}", article.id), &token)
        .await
        .expect(StatusCode::OK);
    edit_as_bot(&app, &token, &article)
        .await
        .expect_error(StatusCode::FORBIDDEN, "bot_rules_outdated");
    as_bot(
        &app,
        Method::POST,
        "/api/v1/articles",
        &token,
        json!({
            "slug": "made-by-a-bot",
            "language": "en",
            "summary": SUMMARY,
            "document": document("article", "Bot"),
            "licence": licence()
        }),
    )
    .await
    .expect_error(StatusCode::FORBIDDEN, "bot_rules_outdated");
    assert_eq!(revision_count(&app, bot).await, 0);

    app.write(
        Method::PUT,
        &format!("/api/v1/bots/{bot}/rules"),
        &jane,
        json!({ "version": BOT_RULES_VERSION }),
    )
    .await
    .expect(StatusCode::OK);
    let introspected = read_as_bot(&app, "/api/v1/bot", &token)
        .await
        .expect(StatusCode::OK);
    assert_eq!(introspected.body["bot"]["rules_accepted"], true);
    edit_as_bot(&app, &token, &article)
        .await
        .expect(StatusCode::CREATED);
    assert_eq!(revision_count(&app, bot).await, 1);
}
