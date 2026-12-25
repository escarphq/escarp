// SPDX-License-Identifier: AGPL-3.0-only

use std::{net::SocketAddr, num::NonZeroUsize, time::Duration};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{
        HeaderMap, Method, Request, StatusCode,
        header::{CONTENT_TYPE, COOKIE, SET_COOKIE},
    },
};
use http_body_util::BodyExt;
use rhemon_api::{
    accounts::{
        BotSettings, EmailVerificationLimits, IdentityId, PasswordHasher, RecipientHashKey,
        Registration, confirm_email_verification, issue_email_verification, register_user,
    },
    app::build_router,
    client_ip::TrustedProxies,
    config::{
        ArticleConfig, BotConfig, DraftConfig, EmailVerificationConfig, RegistrationConfig,
        SessionConfig,
    },
    licences::{CURRENT_LICENCE_KEY, CURRENT_TERMS_VERSION},
    state::AppState,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

pub const PASSWORD: &str = "correct horse battery staple";
pub const BOT_RULES_VERSION: &str = "test-rules";
const CLIENT: &str = "198.51.100.7";
const CSRF_HEADER: &str = "x-csrf-token";
const UNLIMITED_REQUESTS: u32 = 1_000;
const VALIDITY: Duration = Duration::from_secs(3600);
const WAIT_ATTEMPTS: u32 = 400;
const WAIT_STEP: Duration = Duration::from_millis(25);

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";

pub const ARTICLE_CHANGES: [&str; 9] = [
    "publish",
    "restore",
    "revert",
    "publish a draft",
    "change the language",
    "change the slug",
    "change the text kind",
    "link a translation",
    "unlink a translation",
];

pub fn document(kind: &str, title: &str) -> Value {
    json!({
        "schema": 1,
        "root": ROOT,
        "nodes": {
            ROOT: { "type": kind, "children": [HEADING] },
            HEADING: { "type": "heading", "content": [{ "type": "text", "text": title }] }
        }
    })
}

pub fn licence() -> Value {
    json!({ "key": CURRENT_LICENCE_KEY, "terms_version": CURRENT_TERMS_VERSION })
}

#[derive(Clone)]
pub struct Session {
    pub user_id: IdentityId,
    pub cookie: String,
    csrf_token: String,
}

impl Session {
    pub fn id(&self) -> Uuid {
        self.user_id.as_uuid()
    }
}

#[derive(Debug)]
pub struct ApiResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Value,
}

impl ApiResponse {
    #[track_caller]
    pub fn expect(self, status: StatusCode) -> Self {
        assert_eq!(self.status, status, "{}", self.body);
        self
    }

    #[track_caller]
    pub fn expect_error(self, status: StatusCode, code: &str) -> Self {
        let response = self.expect(status);
        assert_eq!(response.body["error"]["code"], code, "{}", response.body);
        response
    }
}

pub struct Change {
    pub article: Uuid,
    pub method: Method,
    pub path: String,
    pub body: Value,
}

struct CreatedArticle {
    id: Uuid,
    revision: Uuid,
    slug: String,
}

#[derive(Clone)]
pub struct TestApp {
    pub router: Router,
    pub pool: PgPool,
}

impl TestApp {
    pub fn new(pool: PgPool) -> Self {
        Self::build(pool, None)
    }

    pub fn with_bot_rules(pool: PgPool) -> Self {
        Self::build(pool, Some(BOT_RULES_VERSION))
    }

    fn build(pool: PgPool, bot_rules: Option<&'static str>) -> Self {
        let sessions = SessionConfig {
            login_rate_limit_requests: UNLIMITED_REQUESTS,
            login_identifier_limit: UNLIMITED_REQUESTS,
            ..SessionConfig::default()
        };
        let articles = ArticleConfig {
            creation_limit: UNLIMITED_REQUESTS,
            publish_limit: UNLIMITED_REQUESTS,
            ..ArticleConfig::default()
        };
        let state = AppState::new(
            pool.clone(),
            &RegistrationConfig::default(),
            &EmailVerificationConfig::default(),
            &sessions,
            &articles,
            TrustedProxies::default(),
            None,
        )
        .with_drafts(&DraftConfig::default())
        .with_bots(
            BotSettings::new(&BotConfig::default(), articles.document_write_concurrency)
                .with_rules_version(bot_rules),
        );
        Self {
            router: build_router(state),
            pool,
        }
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        session: Option<&Session>,
        body: &Value,
    ) -> ApiResponse {
        let mut builder = Request::builder().method(method).uri(path);
        if let Some(session) = session {
            builder = builder
                .header(COOKIE, &session.cookie)
                .header(CSRF_HEADER, &session.csrf_token);
        }
        let mut request = if body.is_null() {
            builder.body(Body::empty()).unwrap()
        } else {
            builder
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))
                .unwrap()
        };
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

    pub async fn read(&self, path: &str, session: Option<&Session>) -> ApiResponse {
        self.send(Method::GET, path, session, &Value::Null).await
    }

    pub async fn write(
        &self,
        method: Method,
        path: &str,
        session: &Session,
        body: Value,
    ) -> ApiResponse {
        self.send(method, path, Some(session), &body).await
    }

    pub async fn apply(&self, session: &Session, change: &Change) -> ApiResponse {
        self.send(
            change.method.clone(),
            &change.path,
            Some(session),
            &change.body,
        )
        .await
    }

    pub async fn sign_in(&self, username: &str) -> Session {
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
        self.log_in(username).await
    }

    pub async fn log_in(&self, username: &str) -> Session {
        let user_id = sqlx::query_scalar("SELECT id FROM identities WHERE username = $1")
            .bind(username)
            .fetch_one(&self.pool)
            .await
            .unwrap();
        let login = json!({ "identifier": username, "password": PASSWORD });
        let response = self
            .send(Method::POST, "/api/v1/auth/login", None, &login)
            .await
            .expect(StatusCode::OK);
        let cookie = response.headers[SET_COOKIE].to_str().unwrap();
        Session {
            user_id,
            cookie: cookie.split(';').next().unwrap().to_owned(),
            csrf_token: response.body["csrf_token"].as_str().unwrap().to_owned(),
        }
    }

    pub async fn hold(&self, session: &Session, permissions: &[&str]) -> Uuid {
        let role = Uuid::now_v7();
        sqlx::query("INSERT INTO roles (id, name) VALUES ($1, $2)")
            .bind(role)
            .bind(format!("Role {}", role.simple()))
            .execute(&self.pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO role_permissions (role_id, permission)
             SELECT $1, unnest($2::text[])",
        )
        .bind(role)
        .bind(permissions)
        .execute(&self.pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO role_assignments (identity_id, role_id) VALUES ($1, $2)")
            .bind(session.user_id)
            .bind(role)
            .execute(&self.pool)
            .await
            .unwrap();
        role
    }

    pub async fn create_article(&self, session: &Session, language: &str) -> Uuid {
        self.create(session, language).await.id
    }

    async fn create(&self, session: &Session, language: &str) -> CreatedArticle {
        let slug = format!("article-{}", Uuid::now_v7().simple());
        let body = json!({
            "slug": slug,
            "language": language,
            "document": document("article", "First"),
            "licence": licence()
        });
        let created = self
            .write(Method::POST, "/api/v1/articles", session, body)
            .await
            .expect(StatusCode::CREATED);
        CreatedArticle {
            id: parse_id(&created.body["id"]),
            revision: parse_id(&created.body["revision"]["id"]),
            slug,
        }
    }

    pub async fn prepare_change(&self, author: &Session, kind: &str) -> Change {
        let article = self.create(author, "en").await;
        let base = format!("/api/v1/articles/{}", article.id);
        let (method, path, body) = match kind {
            "publish" => (
                Method::POST,
                format!("{base}/revisions"),
                revision_body(article.revision),
            ),
            "restore" => {
                let second = self
                    .write(
                        Method::POST,
                        &format!("{base}/revisions"),
                        author,
                        revision_body(article.revision),
                    )
                    .await
                    .expect(StatusCode::CREATED);
                (
                    Method::POST,
                    format!("{base}/revisions/{}/restore", article.revision),
                    json!({
                        "base_revision_id": second.body["revision"]["id"],
                        "licence": licence()
                    }),
                )
            }
            "revert" => {
                let second = self
                    .write(
                        Method::POST,
                        &format!("{base}/revisions"),
                        author,
                        revision_body(article.revision),
                    )
                    .await
                    .expect(StatusCode::CREATED);
                (
                    Method::POST,
                    format!(
                        "{base}/revisions/{}/revert",
                        second.body["revision"]["id"].as_str().unwrap()
                    ),
                    json!({
                        "base_revision_id": second.body["revision"]["id"],
                        "licence": licence()
                    }),
                )
            }
            "publish a draft" => {
                let draft = json!({
                    "kind": "article",
                    "article_id": article.id,
                    "base_revision_id": article.revision,
                    "document": document("article", "Drafted")
                });
                self.prepare_draft(author, draft).await
            }
            "change the language" => (
                Method::PUT,
                format!("{base}/language"),
                json!({ "language": "fr", "expected_language": "en" }),
            ),
            "change the slug" => (
                Method::PUT,
                format!("{base}/slug"),
                json!({
                    "slug": format!("{}-new", article.slug),
                    "expected_slug": article.slug,
                    "expected_language": "en",
                    "reason": "A clearer address"
                }),
            ),
            "change the text kind" => (
                Method::PUT,
                format!("{base}/text-kind"),
                json!({ "text_kind": "essay", "expected_kind": "article" }),
            ),
            "link a translation" => {
                let other = self.create(author, "de").await;
                (
                    Method::PUT,
                    format!("{base}/translation-group"),
                    json!({ "article_id": other.id }),
                )
            }
            "unlink a translation" => {
                let other = self.create(author, "de").await;
                self.write(
                    Method::PUT,
                    &format!("{base}/translation-group"),
                    author,
                    json!({ "article_id": other.id }),
                )
                .await
                .expect(StatusCode::OK);
                let group: Uuid =
                    sqlx::query_scalar("SELECT translation_group_id FROM articles WHERE id = $1")
                        .bind(article.id)
                        .fetch_one(&self.pool)
                        .await
                        .unwrap();
                (
                    Method::DELETE,
                    format!("{base}/translation-group?group_id={group}"),
                    Value::Null,
                )
            }
            _ => unreachable!("{kind}"),
        };
        Change {
            article: article.id,
            method,
            path,
            body,
        }
    }

    pub async fn prepare_draft(&self, author: &Session, draft: Value) -> (Method, String, Value) {
        let created = self
            .write(Method::POST, "/api/v1/drafts", author, draft)
            .await
            .expect(StatusCode::CREATED);
        let draft = parse_id(&created.body["draft"]["id"]);
        (
            Method::POST,
            format!("/api/v1/drafts/{draft}/publish"),
            json!({ "version": 1, "licence": licence() }),
        )
    }

    pub async fn audit_entries(&self, target: Uuid) -> Vec<(String, Option<Uuid>, String, Value)> {
        sqlx::query_as(
            "SELECT action, actor_id, target_type, details FROM audit_log_entries
             WHERE target_id = $1 ORDER BY id",
        )
        .bind(target)
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }

    pub async fn wait_for_lock_waiters(&self, expected: i64) {
        for _ in 0..WAIT_ATTEMPTS {
            let waiting: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_stat_activity
                 WHERE datname = current_database() AND wait_event_type = 'Lock'",
            )
            .fetch_one(&self.pool)
            .await
            .unwrap();
            if waiting >= expected {
                return;
            }
            tokio::time::sleep(WAIT_STEP).await;
        }
        panic!("no request waited for the lock");
    }
}

fn revision_body(base: Uuid) -> Value {
    json!({
        "base_revision_id": base,
        "document": document("article", "Second"),
        "licence": licence()
    })
}

pub fn parse_id(value: &Value) -> Uuid {
    value.as_str().unwrap().parse().unwrap()
}
