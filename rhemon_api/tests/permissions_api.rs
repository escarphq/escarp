// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{net::SocketAddr, time::Duration};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{
        Method, Request, StatusCode,
        header::{CACHE_CONTROL, CONTENT_TYPE, COOKIE, SET_COOKIE},
    },
};
use http_body_util::BodyExt;
use rhemon_api::{
    accounts::{
        EmailVerificationLimits, IdentityId, RecipientHashKey, confirm_email_verification,
        issue_email_verification,
    },
    app::build_router,
    client_ip::TrustedProxies,
    config::{ArticleConfig, EmailVerificationConfig, RegistrationConfig, SessionConfig},
    permissions::{GrantAdministratorError, Permission, grant_administrator},
    state::AppState,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const CLIENT: &str = "198.51.100.7";
const PASSWORD: &str = "correct horse battery staple";
const UNLIMITED_REQUESTS: u32 = 1_000;
const ALL_PERMISSIONS: [&str; 15] = [
    "accounts.admit",
    "accounts.restrict",
    "articles.edit_protected",
    "articles.protect",
    "audit_log.read",
    "bots.manage",
    "content.redact",
    "discussions.moderate",
    "instance.configure",
    "invitations.manage",
    "media.remove",
    "reports.manage",
    "roles.assign",
    "roles.manage",
    "system.view",
];

#[derive(Clone)]
struct TestApp {
    router: Router,
    pool: PgPool,
}

#[derive(Debug)]
struct ApiResponse {
    status: StatusCode,
    cache_control: Option<String>,
    body: Value,
}

impl ApiResponse {
    fn error_code(&self) -> &str {
        self.body["error"]["code"].as_str().unwrap()
    }
}

#[derive(Clone)]
struct Session {
    cookie: String,
    csrf_token: String,
    identity_id: Uuid,
}

impl TestApp {
    fn new(pool: PgPool) -> Self {
        let registration = RegistrationConfig {
            rate_limit_requests: UNLIMITED_REQUESTS,
            ..RegistrationConfig::default()
        };
        let sessions = SessionConfig {
            login_rate_limit_requests: UNLIMITED_REQUESTS,
            login_identifier_limit: UNLIMITED_REQUESTS,
            ..SessionConfig::default()
        };
        let router = build_router(AppState::new(
            pool.clone(),
            &registration,
            &EmailVerificationConfig::default(),
            &sessions,
            &ArticleConfig::default(),
            TrustedProxies::default(),
            None,
        ));
        Self { router, pool }
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        session: Option<&Session>,
        csrf: bool,
        body: Option<Value>,
    ) -> ApiResponse {
        let mut builder = Request::builder().method(method).uri(path);
        if let Some(session) = session {
            builder = builder.header(COOKIE, &session.cookie);
            if csrf {
                builder = builder.header("x-csrf-token", &session.csrf_token);
            }
        }
        let mut request = match body {
            Some(body) => builder
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
            None => builder.body(Body::empty()).unwrap(),
        };
        let peer = SocketAddr::new(CLIENT.parse().unwrap(), 50_000);
        request.extensions_mut().insert(ConnectInfo(peer));

        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let cache_control = response
            .headers()
            .get(CACHE_CONTROL)
            .map(|value| value.to_str().unwrap().to_owned());
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        ApiResponse {
            status,
            cache_control,
            body,
        }
    }

    async fn get(&self, path: &str, session: &Session) -> ApiResponse {
        self.send(Method::GET, path, Some(session), false, None)
            .await
    }

    async fn change(
        &self,
        method: Method,
        path: &str,
        session: &Session,
        body: Option<Value>,
    ) -> ApiResponse {
        self.send(method, path, Some(session), true, body).await
    }

    async fn register(&self, username: &str) -> Uuid {
        let body = json!({
            "username": username,
            "email": format!("{username}@example.com"),
            "password": PASSWORD,
        });
        let response = self
            .send(
                Method::POST,
                "/api/v1/auth/register",
                None,
                false,
                Some(body),
            )
            .await;
        assert_eq!(response.status, StatusCode::ACCEPTED);
        sqlx::query_scalar("SELECT id FROM identities WHERE username = $1")
            .bind(username)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn register_verified(&self, username: &str) -> Uuid {
        let id = self.register(username).await;
        let identity_id: IdentityId = sqlx::query_scalar("SELECT id FROM users WHERE id = $1")
            .bind(id)
            .fetch_one(&self.pool)
            .await
            .unwrap();
        let limits = EmailVerificationLimits {
            per_recipient: UNLIMITED_REQUESTS,
            per_account: UNLIMITED_REQUESTS,
            window: Duration::from_secs(3600),
        };
        let key = RecipientHashKey::from_hex(&"5e".repeat(32)).unwrap();
        let issued = issue_email_verification(
            &self.pool,
            identity_id,
            &limits,
            &key,
            Duration::from_secs(3600),
        )
        .await
        .unwrap();
        confirm_email_verification(&self.pool, issued.token.as_str())
            .await
            .unwrap();
        id
    }

    async fn log_in(&self, username: &str) -> Session {
        let body = json!({ "identifier": username, "password": PASSWORD });
        let mut request = Request::builder()
            .method(Method::POST)
            .uri("/api/v1/auth/login")
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let peer = SocketAddr::new(CLIENT.parse().unwrap(), 50_000);
        request.extensions_mut().insert(ConnectInfo(peer));
        let response = self.router.clone().oneshot(request).await.unwrap();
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
            cookie,
            csrf_token: body["csrf_token"].as_str().unwrap().to_owned(),
            identity_id: body["account"]["id"].as_str().unwrap().parse().unwrap(),
        }
    }

    async fn administrator(&self, username: &str) -> Session {
        self.register_verified(username).await;
        grant_administrator(&self.pool, username).await.unwrap();
        self.log_in(username).await
    }

    async fn member(&self, username: &str) -> Session {
        self.register_verified(username).await;
        self.log_in(username).await
    }

    async fn create_role(&self, session: &Session, name: &str, permissions: &[&str]) -> String {
        let response = self
            .change(
                Method::POST,
                "/api/v1/roles",
                session,
                Some(json!({ "name": name, "permissions": permissions })),
            )
            .await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        response.body["role"]["id"].as_str().unwrap().to_owned()
    }

    async fn assign(&self, session: &Session, identity: Uuid, role_id: &str) -> ApiResponse {
        self.change(
            Method::PUT,
            &format!("/api/v1/identities/{identity}/roles/{role_id}"),
            session,
            None,
        )
        .await
    }

    async fn unassign(&self, session: &Session, identity: Uuid, role_id: &str) -> ApiResponse {
        self.change(
            Method::DELETE,
            &format!("/api/v1/identities/{identity}/roles/{role_id}"),
            session,
            None,
        )
        .await
    }

    async fn permissions_of(&self, session: &Session) -> Vec<String> {
        let response = self.get("/api/v1/account/permissions", session).await;
        assert_eq!(response.status, StatusCode::OK);
        serde_json::from_value(response.body["permissions"].clone()).unwrap()
    }

    async fn administrator_role_id(&self) -> String {
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM roles WHERE name = 'Administrator'")
            .fetch_one(&self.pool)
            .await
            .unwrap()
            .to_string()
    }

    async fn audit_actions(&self, session: &Session) -> Vec<String> {
        let response = self.get("/api/v1/audit-log", session).await;
        assert_eq!(response.status, StatusCode::OK);
        response.body["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["action"].as_str().unwrap().to_owned())
            .collect()
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn grants_the_first_administrator_from_the_command_line(pool: PgPool) {
    let app = TestApp::new(pool);
    app.register_verified("alice").await;

    let first = grant_administrator(&app.pool, "alice").await.unwrap();
    let second = grant_administrator(&app.pool, "alice").await.unwrap();

    assert!(first.role_created && first.newly_assigned);
    assert_eq!(first.added_permissions, Permission::ALL);
    assert!(!second.role_created && !second.newly_assigned);
    assert!(second.added_permissions.is_empty());
    assert_eq!(first.role_id, second.role_id);

    let session = app.log_in("alice").await;
    assert_eq!(app.permissions_of(&session).await, ALL_PERMISSIONS);
    let log = app.get("/api/v1/audit-log", &session).await;
    let entries = log.body["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["action"], "administrator.granted");
    assert!(entries[0]["actor"].is_null());
    assert_eq!(entries[0]["target"]["type"], "identity");
    assert_eq!(entries[0]["target"]["username"], "alice");
    assert_eq!(entries[0]["details"]["source"], "command_line");
}

#[sqlx::test(migrations = "../migrations")]
async fn grants_administrators_whose_username_became_reserved(pool: PgPool) {
    let app = TestApp::new(pool);
    app.register_verified("alice").await;
    sqlx::query("UPDATE identities SET username = 'rhemon'")
        .execute(&app.pool)
        .await
        .unwrap();

    let grant = grant_administrator(&app.pool, "rhemon").await.unwrap();

    assert!(grant.newly_assigned);
}

#[sqlx::test(migrations = "../migrations")]
async fn grants_administrators_only_to_verified_accounts(pool: PgPool) {
    let app = TestApp::new(pool);
    app.register("penny").await;

    for username in ["penny", "nobody", "not a username"] {
        let result = grant_administrator(&app.pool, username).await;

        assert!(matches!(
            result,
            Err(GrantAdministratorError::UnknownAccount)
        ));
    }
    let roles: i64 = sqlx::query_scalar("SELECT count(*) FROM roles")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(roles, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn completes_the_administrator_role_with_new_permissions(pool: PgPool) {
    let app = TestApp::new(pool);
    app.register_verified("alice").await;
    grant_administrator(&app.pool, "alice").await.unwrap();
    sqlx::query("DELETE FROM role_permissions WHERE permission = 'audit_log.read'")
        .execute(&app.pool)
        .await
        .unwrap();

    let grant = grant_administrator(&app.pool, "alice").await.unwrap();

    assert_eq!(grant.added_permissions, [Permission::AuditLogRead]);
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_a_session(pool: PgPool) {
    let app = TestApp::new(pool);

    for (method, path) in [
        (Method::GET, "/api/v1/permissions"),
        (Method::GET, "/api/v1/account/permissions"),
        (Method::GET, "/api/v1/roles"),
        (Method::POST, "/api/v1/roles"),
        (Method::GET, "/api/v1/audit-log"),
    ] {
        let response = app.send(method.clone(), path, None, false, None).await;

        assert_eq!(response.status, StatusCode::UNAUTHORIZED, "{method} {path}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn denies_accounts_without_permissions(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    let member = app.member("mira").await;
    let role_id = app.administrator_role_id().await;

    assert!(app.permissions_of(&member).await.is_empty());
    let catalog = app.get("/api/v1/permissions", &member).await;
    assert_eq!(catalog.status, StatusCode::OK);
    assert_eq!(
        catalog.body["permissions"].as_array().unwrap().len(),
        ALL_PERMISSIONS.len()
    );

    let responses = [
        app.get("/api/v1/roles", &member).await,
        app.get(&format!("/api/v1/roles/{role_id}"), &member).await,
        app.get("/api/v1/audit-log", &member).await,
        app.get("/api/v1/audit-log?actor=alice", &member).await,
        app.get("/api/v1/identities?query=al", &member).await,
        app.get("/api/v1/identities?permission=reports.manage", &member)
            .await,
        app.get(
            &format!("/api/v1/identities/{}/roles", admin.identity_id),
            &member,
        )
        .await,
        app.change(
            Method::POST,
            "/api/v1/roles",
            &member,
            Some(json!({ "name": "Helpers" })),
        )
        .await,
        app.change(
            Method::DELETE,
            &format!("/api/v1/roles/{role_id}"),
            &member,
            None,
        )
        .await,
        app.assign(&member, member.identity_id, &role_id).await,
        app.unassign(&member, admin.identity_id, &role_id).await,
    ];
    for response in responses {
        assert_eq!(response.status, StatusCode::FORBIDDEN, "{}", response.body);
        assert_eq!(response.error_code(), "permission_denied");
    }
    assert!(app.permissions_of(&member).await.is_empty());
    assert_eq!(app.permissions_of(&admin).await, ALL_PERMISSIONS);
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_the_csrf_token_for_changes(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;

    let response = app
        .send(
            Method::POST,
            "/api/v1/roles",
            Some(&admin),
            false,
            Some(json!({ "name": "Helpers" })),
        )
        .await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
    assert_eq!(response.error_code(), "csrf_token_invalid");
}

#[sqlx::test(migrations = "../migrations")]
async fn manages_roles_and_their_permissions(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;

    let created = app
        .change(
            Method::POST,
            "/api/v1/roles",
            &admin,
            Some(
                json!({ "name": " Moderators ", "permissions": ["roles.assign", "roles.assign"] }),
            ),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED);
    assert_eq!(created.body["role"]["name"], "Moderators");
    assert_eq!(created.body["role"]["permissions"], json!(["roles.assign"]));
    let role_id = created.body["role"]["id"].as_str().unwrap().to_owned();
    let path = format!("/api/v1/roles/{role_id}");

    let renamed = app
        .change(
            Method::PATCH,
            &path,
            &admin,
            Some(json!({ "name": "Stewards" })),
        )
        .await;
    assert_eq!(renamed.body["role"]["name"], "Stewards");

    let permission_path = format!("{path}/permissions/audit_log.read");
    for _ in 0..2 {
        let granted = app
            .change(Method::PUT, &permission_path, &admin, None)
            .await;
        assert_eq!(granted.status, StatusCode::NO_CONTENT);
    }
    let shown = app.get(&path, &admin).await;
    assert_eq!(
        shown.body["role"]["permissions"],
        json!(["audit_log.read", "roles.assign"])
    );

    let revoked = app
        .change(Method::DELETE, &permission_path, &admin, None)
        .await;
    assert_eq!(revoked.status, StatusCode::NO_CONTENT);
    let listed = app.get("/api/v1/roles", &admin).await;
    let names: Vec<&str> = listed.body["roles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|role| role["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Administrator", "Stewards"]);

    let deleted = app.change(Method::DELETE, &path, &admin, None).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    assert_eq!(app.get(&path, &admin).await.status, StatusCode::NOT_FOUND);

    assert_eq!(
        app.audit_actions(&admin).await,
        [
            "role.deleted",
            "role.permission_revoked",
            "role.permission_granted",
            "role.renamed",
            "role.created",
            "administrator.granted",
        ]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_role_changes(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    let role_id = app.create_role(&admin, "Helpers", &[]).await;

    let cases = [
        (
            json!({ "name": "  " }),
            StatusCode::BAD_REQUEST,
            "invalid_role_name",
        ),
        (
            json!({ "name": "Admin\u{202E}" }),
            StatusCode::BAD_REQUEST,
            "invalid_role_name",
        ),
        (
            json!({ "name": "Editors", "permissions": ["articles.delete"] }),
            StatusCode::BAD_REQUEST,
            "unknown_permission",
        ),
        (
            json!({ "permissions": [] }),
            StatusCode::BAD_REQUEST,
            "invalid_request_body",
        ),
        (
            json!({ "name": "helpers" }),
            StatusCode::CONFLICT,
            "role_name_taken",
        ),
        (
            json!({ "name": "ADMINISTRATOR" }),
            StatusCode::CONFLICT,
            "role_name_taken",
        ),
    ];
    for (body, status, code) in cases {
        let response = app
            .change(Method::POST, "/api/v1/roles", &admin, Some(body.clone()))
            .await;

        assert_eq!(response.status, status, "{body}");
        assert_eq!(response.error_code(), code);
    }

    let renamed = app
        .change(
            Method::PATCH,
            &format!("/api/v1/roles/{role_id}"),
            &admin,
            Some(json!({ "name": "Administrator" })),
        )
        .await;
    assert_eq!(renamed.error_code(), "role_name_taken");
    let recased = app
        .change(
            Method::PATCH,
            &format!("/api/v1/roles/{role_id}"),
            &admin,
            Some(json!({ "name": "HELPERS" })),
        )
        .await;
    assert_eq!(recased.status, StatusCode::OK);
    assert_eq!(recased.body["role"]["name"], "HELPERS");

    for path in [
        format!("/api/v1/roles/{role_id}/permissions/articles.delete"),
        "/api/v1/roles/not-a-role/permissions/roles.assign".to_owned(),
        format!("/api/v1/roles/{}/permissions/roles.assign", Uuid::now_v7()),
    ] {
        let response = app.change(Method::PUT, &path, &admin, None).await;

        assert_eq!(response.status, StatusCode::NOT_FOUND, "{path}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn assigns_roles_to_verified_accounts_only(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    let member = app.member("mira").await;
    let pending = app.register("penny").await;
    let bot = Uuid::now_v7();
    sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, 'bot', 'helper_bot')")
        .bind(bot)
        .execute(&app.pool)
        .await
        .unwrap();
    let role_id = app
        .create_role(&admin, "Auditors", &["audit_log.read"])
        .await;

    for _ in 0..2 {
        let assigned = app.assign(&admin, member.identity_id, &role_id).await;
        assert_eq!(assigned.status, StatusCode::NO_CONTENT);
    }
    assert_eq!(app.permissions_of(&member).await, ["audit_log.read"]);
    assert_eq!(
        app.get("/api/v1/audit-log", &member).await.status,
        StatusCode::OK
    );
    let bot_assignment = app.assign(&admin, bot, &role_id).await;
    assert_eq!(bot_assignment.status, StatusCode::CONFLICT);
    assert_eq!(bot_assignment.error_code(), "identity_not_eligible");
    let bot_roles = app
        .get(&format!("/api/v1/identities/{bot}/roles"), &admin)
        .await;
    assert_eq!(bot_roles.body["roles"], json!([]));
    let inserted =
        sqlx::query("INSERT INTO role_assignments (identity_id, role_id) VALUES ($1, $2::uuid)")
            .bind(bot)
            .bind(&role_id)
            .execute(&app.pool)
            .await;
    assert!(inserted.is_err());

    let unverified = app.assign(&admin, pending, &role_id).await;
    assert_eq!(unverified.status, StatusCode::CONFLICT);
    assert_eq!(unverified.error_code(), "identity_not_eligible");
    assert_eq!(
        app.assign(&admin, Uuid::now_v7(), &role_id).await.status,
        StatusCode::NOT_FOUND
    );

    let removed = app.unassign(&admin, member.identity_id, &role_id).await;
    assert_eq!(removed.status, StatusCode::NO_CONTENT);
    assert!(app.permissions_of(&member).await.is_empty());
    assert_eq!(
        app.get("/api/v1/audit-log", &member).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.unassign(&admin, member.identity_id, &role_id)
            .await
            .status,
        StatusCode::NOT_FOUND
    );

    let log = app.get("/api/v1/audit-log?limit=1", &admin).await;
    let entry = &log.body["entries"][0];
    assert_eq!(entry["action"], "role.unassigned");
    assert_eq!(entry["actor"]["username"], "alice");
    assert_eq!(entry["target"]["username"], "mira");
    assert_eq!(entry["details"]["role_name"], "Auditors");

    let deleted = app
        .change(
            Method::DELETE,
            &format!("/api/v1/roles/{role_id}"),
            &admin,
            None,
        )
        .await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    let log = app.get("/api/v1/audit-log?limit=1", &admin).await;
    assert_eq!(log.body["entries"][0]["action"], "role.deleted");
    assert_eq!(log.body["entries"][0]["details"]["holders"], json!([]));
}

#[sqlx::test(migrations = "../migrations")]
async fn role_changes_apply_to_existing_sessions(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    let member = app.member("mira").await;
    let role_id = app.create_role(&admin, "Reviewers", &[]).await;
    let set_permission = |method: Method, permission: &'static str| {
        let app = app.clone();
        let admin = admin.clone();
        let path = format!("/api/v1/roles/{role_id}/permissions/{permission}");
        async move {
            let response = app.change(method, &path, &admin, None).await;
            assert_eq!(response.status, StatusCode::NO_CONTENT);
        }
    };
    let create_role = |name: &'static str| {
        let app = app.clone();
        let member = member.clone();
        async move {
            app.change(
                Method::POST,
                "/api/v1/roles",
                &member,
                Some(json!({ "name": name })),
            )
            .await
            .status
        }
    };

    assert_eq!(
        app.assign(&admin, member.identity_id, &role_id)
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        app.get("/api/v1/audit-log", &member).await.status,
        StatusCode::FORBIDDEN
    );

    set_permission(Method::PUT, "audit_log.read").await;
    assert_eq!(
        app.get("/api/v1/audit-log", &member).await.status,
        StatusCode::OK
    );

    set_permission(Method::PUT, "roles.manage").await;
    assert_eq!(create_role("Editors").await, StatusCode::CREATED);

    set_permission(Method::DELETE, "roles.manage").await;
    assert_eq!(create_role("Translators").await, StatusCode::FORBIDDEN);
    assert_eq!(
        app.get("/api/v1/audit-log", &member).await.status,
        StatusCode::OK
    );

    let deleted = app
        .change(
            Method::DELETE,
            &format!("/api/v1/roles/{role_id}"),
            &admin,
            None,
        )
        .await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    assert_eq!(
        app.get("/api/v1/audit-log", &member).await.status,
        StatusCode::FORBIDDEN
    );
    assert!(app.permissions_of(&member).await.is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn only_verified_accounts_and_bots_can_hold_roles(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    let former = app.register_verified("fred").await;
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(former)
        .execute(&app.pool)
        .await
        .unwrap();
    let mut ineligible = vec![former];
    for (kind, username) in [("organization", "rhemon_org"), ("system", "rhemon_system")] {
        let id = Uuid::now_v7();
        sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, $2, $3)")
            .bind(id)
            .bind(kind)
            .bind(username)
            .execute(&app.pool)
            .await
            .unwrap();
        ineligible.push(id);
    }
    let role_id = app.create_role(&admin, "Helpers", &[]).await;

    for identity in ineligible {
        let response = app.assign(&admin, identity, &role_id).await;

        assert_eq!(response.status, StatusCode::CONFLICT, "{identity}");
        assert_eq!(response.error_code(), "identity_not_eligible");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn role_changes_cannot_affect_more_privileged_holders(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    let manager = app.member("manu").await;
    let senior = app.member("sven").await;
    let assigner = app.member("asa").await;
    let managers = app
        .create_role(&admin, "Managers", &["roles.assign", "roles.manage"])
        .await;
    let operators = app
        .create_role(&admin, "Operators", &["roles.manage"])
        .await;
    let auditors = app
        .create_role(&admin, "Auditors", &["audit_log.read"])
        .await;
    let assigners = app
        .create_role(&admin, "Assigners", &["roles.assign"])
        .await;
    let curators = app
        .create_role(&admin, "Curators", &["audit_log.read", "roles.manage"])
        .await;
    app.assign(&admin, manager.identity_id, &managers).await;
    app.assign(&admin, senior.identity_id, &operators).await;
    app.assign(&admin, senior.identity_id, &auditors).await;
    app.assign(&admin, assigner.identity_id, &assigners).await;

    let denied = [
        app.change(
            Method::DELETE,
            &format!("/api/v1/roles/{operators}/permissions/roles.manage"),
            &manager,
            None,
        )
        .await,
        app.change(
            Method::PUT,
            &format!("/api/v1/roles/{operators}/permissions/roles.assign"),
            &manager,
            None,
        )
        .await,
        app.change(
            Method::DELETE,
            &format!("/api/v1/roles/{operators}"),
            &manager,
            None,
        )
        .await,
    ];
    for response in denied {
        assert_eq!(response.status, StatusCode::FORBIDDEN, "{}", response.body);
        assert_eq!(response.error_code(), "permission_denied");
    }
    assert_eq!(
        app.permissions_of(&senior).await,
        ["audit_log.read", "roles.manage"]
    );

    let curator = app.member("cora").await;
    app.assign(&admin, curator.identity_id, &curators).await;
    let empty = app.create_role(&curator, "Empty", &[]).await;
    assert_eq!(
        app.assign(&assigner, assigner.identity_id, &empty)
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    let collusion = app
        .change(
            Method::PUT,
            &format!("/api/v1/roles/{empty}/permissions/roles.manage"),
            &curator,
            None,
        )
        .await;
    assert_eq!(collusion.status, StatusCode::FORBIDDEN);
    assert_eq!(app.permissions_of(&assigner).await, ["roles.assign"]);
}

#[sqlx::test(migrations = "../migrations")]
async fn roles_with_unknown_permissions_cannot_be_managed(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    let member = app.member("mira").await;
    let legacy = app.create_role(&admin, "Legacy", &[]).await;
    sqlx::query(
        "INSERT INTO role_permissions (role_id, permission) VALUES ($1, 'articles.retired')",
    )
    .bind(Uuid::parse_str(&legacy).unwrap())
    .execute(&app.pool)
    .await
    .unwrap();

    let shown = app.get(&format!("/api/v1/roles/{legacy}"), &admin).await;
    assert_eq!(shown.body["role"]["permissions"], json!([]));
    for response in [
        app.assign(&admin, member.identity_id, &legacy).await,
        app.change(
            Method::DELETE,
            &format!("/api/v1/roles/{legacy}"),
            &admin,
            None,
        )
        .await,
    ] {
        assert_eq!(response.status, StatusCode::FORBIDDEN, "{}", response.body);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn refuses_to_complete_a_shared_incomplete_administrator_role(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    let member = app.member("mira").await;
    app.register_verified("bob").await;
    let original = app.administrator_role_id().await;
    app.change(
        Method::PATCH,
        &format!("/api/v1/roles/{original}"),
        &admin,
        Some(json!({ "name": "Admins" })),
    )
    .await;
    let decoy = app.create_role(&admin, "administrator", &[]).await;
    app.assign(&admin, member.identity_id, &decoy).await;

    let result = grant_administrator(&app.pool, "bob").await;

    assert!(matches!(
        result,
        Err(GrantAdministratorError::SharedIncompleteRole)
    ));
    assert!(app.permissions_of(&member).await.is_empty());
    let bob = app.log_in("bob").await;
    assert!(app.permissions_of(&bob).await.is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn guards_administrators_with_permissions_from_several_roles(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    let successor = app.member("sam").await;
    let first = app
        .create_role(
            &admin,
            "Auditing",
            &[
                "accounts.admit",
                "accounts.restrict",
                "articles.edit_protected",
                "articles.protect",
                "audit_log.read",
                "bots.manage",
                "content.redact",
                "discussions.moderate",
                "instance.configure",
                "invitations.manage",
                "media.remove",
                "reports.manage",
                "roles.assign",
                "system.view",
            ],
        )
        .await;
    let second = app.create_role(&admin, "Managing", &["roles.manage"]).await;
    app.assign(&admin, successor.identity_id, &first).await;
    app.assign(&admin, successor.identity_id, &second).await;
    let administrator_role = app.administrator_role_id().await;
    let stepped_down = app
        .unassign(&admin, admin.identity_id, &administrator_role)
        .await;
    assert_eq!(stepped_down.status, StatusCode::NO_CONTENT);

    let revoked = app
        .change(
            Method::DELETE,
            &format!("/api/v1/roles/{second}/permissions/roles.manage"),
            &successor,
            None,
        )
        .await;

    assert_eq!(revoked.status, StatusCode::CONFLICT);
    assert_eq!(revoked.error_code(), "last_administrator");
    assert_eq!(app.permissions_of(&successor).await, ALL_PERMISSIONS);
}

#[sqlx::test(migrations = "../migrations")]
async fn role_managers_cannot_exceed_their_own_permissions(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    let manager = app.member("manu").await;
    let managers = app
        .create_role(&admin, "Role managers", &["roles.manage"])
        .await;
    app.assign(&admin, manager.identity_id, &managers).await;
    let administrator_role = app.administrator_role_id().await;

    let denied = [
        app.change(
            Method::POST,
            "/api/v1/roles",
            &manager,
            Some(json!({ "name": "Auditors", "permissions": ["audit_log.read"] })),
        )
        .await,
        app.change(
            Method::PUT,
            &format!("/api/v1/roles/{managers}/permissions/roles.assign"),
            &manager,
            None,
        )
        .await,
        app.change(
            Method::PATCH,
            &format!("/api/v1/roles/{administrator_role}"),
            &manager,
            Some(json!({ "name": "Former administrators" })),
        )
        .await,
        app.change(
            Method::DELETE,
            &format!("/api/v1/roles/{administrator_role}/permissions/roles.assign"),
            &manager,
            None,
        )
        .await,
        app.change(
            Method::DELETE,
            &format!("/api/v1/roles/{administrator_role}"),
            &manager,
            None,
        )
        .await,
        app.assign(&manager, manager.identity_id, &administrator_role)
            .await,
    ];
    for response in denied {
        assert_eq!(response.status, StatusCode::FORBIDDEN, "{}", response.body);
        assert_eq!(response.error_code(), "permission_denied");
    }
    assert_eq!(app.permissions_of(&manager).await, ["roles.manage"]);

    let helpers = app
        .create_role(&manager, "Helpers", &["roles.manage"])
        .await;
    let removed = app
        .change(
            Method::DELETE,
            &format!("/api/v1/roles/{helpers}"),
            &manager,
            None,
        )
        .await;
    assert_eq!(removed.status, StatusCode::NO_CONTENT);
}

#[sqlx::test(migrations = "../migrations")]
async fn role_assigners_cannot_escalate_or_strip_more_privileged_accounts(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    let assigner = app.member("asa").await;
    let member = app.member("mira").await;
    let assigners = app
        .create_role(&admin, "Assigners", &["roles.assign"])
        .await;
    let auditors = app
        .create_role(&admin, "Auditors", &["audit_log.read"])
        .await;
    app.assign(&admin, assigner.identity_id, &assigners).await;
    let administrator_role = app.administrator_role_id().await;

    let denied = [
        app.assign(&assigner, assigner.identity_id, &administrator_role)
            .await,
        app.assign(&assigner, assigner.identity_id, &auditors).await,
        app.assign(&assigner, member.identity_id, &auditors).await,
        app.unassign(&assigner, admin.identity_id, &administrator_role)
            .await,
        app.assign(&assigner, admin.identity_id, &assigners).await,
    ];
    for response in denied {
        assert_eq!(response.status, StatusCode::FORBIDDEN, "{}", response.body);
        assert_eq!(response.error_code(), "permission_denied");
    }

    assert_eq!(
        app.assign(&assigner, member.identity_id, &assigners)
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(app.permissions_of(&member).await, ["roles.assign"]);
    assert_eq!(app.permissions_of(&assigner).await, ["roles.assign"]);
    assert_eq!(app.permissions_of(&admin).await, ALL_PERMISSIONS);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_at_least_one_administrator(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    let role_id = app.administrator_role_id().await;

    let attempts = [
        app.unassign(&admin, admin.identity_id, &role_id).await,
        app.change(
            Method::DELETE,
            &format!("/api/v1/roles/{role_id}/permissions/audit_log.read"),
            &admin,
            None,
        )
        .await,
        app.change(
            Method::DELETE,
            &format!("/api/v1/roles/{role_id}"),
            &admin,
            None,
        )
        .await,
    ];
    for response in attempts {
        assert_eq!(response.status, StatusCode::CONFLICT, "{}", response.body);
        assert_eq!(response.error_code(), "last_administrator");
    }
    assert_eq!(app.permissions_of(&admin).await, ALL_PERMISSIONS);

    let successor = app.member("sam").await;
    app.assign(&admin, successor.identity_id, &role_id).await;
    let stepped_down = app.unassign(&admin, admin.identity_id, &role_id).await;

    assert_eq!(stepped_down.status, StatusCode::NO_CONTENT);
    assert!(app.permissions_of(&admin).await.is_empty());
    assert_eq!(app.permissions_of(&successor).await, ALL_PERMISSIONS);
}

#[sqlx::test(migrations = "../migrations")]
async fn serializes_concurrent_role_changes(pool: PgPool) {
    let app = TestApp::new(pool);
    let first = app.administrator("fiona").await;
    let second = app.administrator("sven").await;
    let role_id = app.administrator_role_id().await;

    let (first_result, second_result) = tokio::join!(
        app.unassign(&first, second.identity_id, &role_id),
        app.unassign(&second, first.identity_id, &role_id),
    );

    let mut statuses = [first_result.status, second_result.status];
    statuses.sort();
    assert_eq!(statuses[0], StatusCode::NO_CONTENT);
    assert!(matches!(
        statuses[1],
        StatusCode::FORBIDDEN | StatusCode::CONFLICT
    ));
    let administrators: i64 = sqlx::query_scalar("SELECT count(*) FROM role_assignments")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(administrators, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn audit_log_entries_cannot_be_changed(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;

    for statement in [
        "UPDATE audit_log_entries SET action = 'role.created'",
        "DELETE FROM audit_log_entries",
        "TRUNCATE audit_log_entries",
    ] {
        let error = sqlx::query(statement).execute(&app.pool).await.unwrap_err();

        assert!(
            error
                .to_string()
                .contains("audit log entries are immutable"),
            "{statement}: {error}"
        );
    }
    for method in [Method::DELETE, Method::PATCH, Method::PUT, Method::POST] {
        let response = app
            .change(method.clone(), "/api/v1/audit-log", &admin, None)
            .await;

        assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED, "{method}");
    }
    assert_eq!(app.audit_actions(&admin).await, ["administrator.granted"]);

    sqlx::query("DELETE FROM identities WHERE username = 'alice'")
        .execute(&app.pool)
        .await
        .unwrap();
    let remaining: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_log_entries")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(remaining, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn pages_through_the_audit_log(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    for name in ["One", "Two", "Three"] {
        app.create_role(&admin, name, &[]).await;
    }

    let first = app.get("/api/v1/audit-log?limit=2", &admin).await;
    let cursor = first.body["next_before"].as_str().unwrap().to_owned();
    let second = app
        .get(
            &format!("/api/v1/audit-log?limit=2&before={cursor}"),
            &admin,
        )
        .await;

    let names = |page: &ApiResponse| -> Vec<String> {
        page.body["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["action"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(names(&first), ["role.created", "role.created"]);
    assert_eq!(names(&second), ["role.created", "administrator.granted"]);
    assert_eq!(first.body["entries"][0]["details"]["name"], "Three");
    assert!(second.body["next_before"].is_string());
    let last = app
        .get(
            &format!(
                "/api/v1/audit-log?limit=2&before={}",
                second.body["next_before"].as_str().unwrap()
            ),
            &admin,
        )
        .await;
    assert!(last.body["entries"].as_array().unwrap().is_empty());
    assert!(last.body["next_before"].is_null());

    let unknown_cursor = app
        .get(
            &format!("/api/v1/audit-log?before={}", Uuid::now_v7()),
            &admin,
        )
        .await;
    assert_eq!(unknown_cursor.status, StatusCode::OK);
    assert_eq!(unknown_cursor.body["entries"].as_array().unwrap().len(), 4);

    for query in [
        "limit=0",
        "limit=101",
        "limit=x",
        "before=nope",
        "actor=not%20a%20name",
        "action=role",
        "action=role.%25",
        "target_type=Role",
        "target_id=nope",
        "from=yesterday",
        "until=2026-02-30T00:00:00Z",
    ] {
        let response = app.get(&format!("/api/v1/audit-log?{query}"), &admin).await;

        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(response.error_code(), "invalid_query");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn combines_audit_log_filters_with_paging(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = app.administrator("alice").await;
    let [carol, role, media] = [Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7()];
    sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, 'bot', 'carol')")
        .bind(carol)
        .execute(&app.pool)
        .await
        .unwrap();
    let mut entries = Vec::new();
    for (actor, action, target_type, target, day) in [
        (Some(carol), "role.created", "role", role, 1),
        (Some(carol), "role.deleted", "role", role, 2),
        (Some(carol), "roles_archive.created", "role", role, 3),
        (Some(alice.identity_id), "role.created", "role", media, 4),
        (Some(carol), "media.removed", "media", media, 5),
        (None, "media.removed", "media", media, 6),
    ] {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO audit_log_entries
                 (id, occurred_at, actor_id, action, target_type, target_id)
             VALUES ($1, make_timestamptz(2026, 3, $2, 12, 0, 0, 'UTC'), $3, $4, $5, $6)",
        )
        .bind(id)
        .bind(day)
        .bind(actor)
        .bind(action)
        .bind(target_type)
        .bind(target)
        .execute(&app.pool)
        .await
        .unwrap();
        entries.push(id.to_string());
    }

    let actor_id = format!("actor={carol}");
    let target_id = format!("target_id={media}");
    let everything = format!(
        "actor=carol&action=role.*&target_type=role&target_id={role}\
         &from=2026-03-01T00:00:00Z&until=2026-03-02T00:00:00Z"
    );
    let cases: [(&str, &[usize]); 10] = [
        ("actor=carol", &[4, 2, 1, 0]),
        (&actor_id, &[4, 2, 1, 0]),
        ("actor=nobody", &[]),
        ("action=role.created", &[3, 0]),
        ("action=role.*", &[3, 1, 0]),
        ("target_type=media", &[5, 4]),
        (&target_id, &[5, 4, 3]),
        (
            "from=2026-03-01T12:00:00Z&until=2026-03-03T12:00:00Z",
            &[1, 0],
        ),
        (
            "from=2026-03-02T12:00:00.000001Z&until=2026-04-01T00:00:00Z",
            &[5, 4, 3, 2],
        ),
        (&everything, &[0]),
    ];
    for (query, expected) in cases {
        let mut found = Vec::new();
        let mut cursor = String::new();
        loop {
            let path = format!("/api/v1/audit-log?limit=1&{query}{cursor}");
            let page = app.get(&path, &alice).await;
            assert_eq!(page.status, StatusCode::OK, "{query}: {}", page.body);
            assert_eq!(page.cache_control.as_deref(), Some("no-store"));
            for entry in page.body["entries"].as_array().unwrap() {
                found.push(entry["id"].as_str().unwrap().to_owned());
            }
            match page.body["next_before"].as_str() {
                Some(next) => cursor = format!("&before={next}"),
                None => break,
            }
        }
        let expected: Vec<String> = expected
            .iter()
            .map(|index| entries[*index].clone())
            .collect();
        assert_eq!(found, expected, "{query}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_identities_newest_first_and_shows_one(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    let member = app.member("bob").await;
    let unverified = app.register("carol").await;
    let restricted = app.member("dave").await;
    sqlx::query(
        "INSERT INTO account_restrictions (id, identity_id, reason, created_by)
         VALUES (gen_random_uuid(), $1, 'Repeated spam', $2)",
    )
    .bind(restricted.identity_id)
    .bind(admin.identity_id)
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE identities SET created_at = (SELECT created_at FROM identities WHERE id = $1)
         WHERE id = $2",
    )
    .bind(member.identity_id)
    .bind(unverified)
    .execute(&app.pool)
    .await
    .unwrap();

    let denied = app.get("/api/v1/identities", &member).await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    let path = format!("/api/v1/identities/{}", member.identity_id);
    assert_eq!(app.get(&path, &member).await.status, StatusCode::FORBIDDEN);

    let all = app.get("/api/v1/identities", &admin).await;
    assert_eq!(all.status, StatusCode::OK, "{}", all.body);
    assert_eq!(all.cache_control.as_deref(), Some("no-store"));
    let mut tied = [member.identity_id.to_string(), unverified.to_string()];
    tied.sort_unstable();
    let expected_order = if tied[0] == unverified.to_string() {
        ["dave", "bob", "carol", "alice"]
    } else {
        ["dave", "carol", "bob", "alice"]
    };
    assert_eq!(usernames(&all), expected_order);
    assert_eq!(all.body["next_cursor"], json!(null));
    assert!(!all.body.to_string().contains("example.com"));

    let mut paged = Vec::new();
    let mut query = "limit=1".to_owned();
    loop {
        let page = app
            .get(&format!("/api/v1/identities?{query}"), &admin)
            .await;
        assert_eq!(page.status, StatusCode::OK, "{}", page.body);
        paged.extend(usernames(&page).into_iter().map(str::to_owned));
        let Some(cursor) = page.body["next_cursor"].as_str() else {
            break;
        };
        query = format!("limit=1&cursor={cursor}");
    }
    assert_eq!(paged, expected_order);

    let shown = app.get(&path, &admin).await;
    assert_eq!(shown.status, StatusCode::OK, "{}", shown.body);
    assert_eq!(shown.cache_control.as_deref(), Some("no-store"));
    assert_eq!(shown.body["username"], "bob");
    assert_eq!(shown.body["kind"], "user");
    assert_eq!(shown.body["verified"], true);
    assert_eq!(shown.body["restricted"], false);
    assert!(shown.body["created_at"].is_string());
    let restricted_path = format!("/api/v1/identities/{}", restricted.identity_id);
    assert_eq!(
        app.get(&restricted_path, &admin).await.body["restricted"],
        true
    );
    let unverified_path = format!("/api/v1/identities/{unverified}");
    assert_eq!(
        app.get(&unverified_path, &admin).await.body["verified"],
        false
    );

    let admitter = app.member("erin").await;
    let admitters = app
        .create_role(&admin, "Admitters", &["accounts.admit"])
        .await;
    app.assign(&admin, admitter.identity_id, &admitters).await;
    let without_restrict = app.get(&restricted_path, &admitter).await;
    assert_eq!(without_restrict.status, StatusCode::OK);
    assert_eq!(without_restrict.body["restricted"], json!(null));
    let listed = app.get("/api/v1/identities", &admitter).await;
    assert_eq!(listed.status, StatusCode::OK);
    for identity in listed.body["identities"].as_array().unwrap() {
        assert_eq!(identity["restricted"], json!(null));
    }

    for missing in [Uuid::now_v7().to_string(), "nobody".to_owned()] {
        let response = app
            .get(&format!("/api/v1/identities/{missing}"), &admin)
            .await;
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{missing}");
    }
    for (query, code) in [
        ("cursor=later", "invalid_cursor"),
        (
            "query=al&cursor=1.00000000-0000-0000-0000-000000000000",
            "invalid_query",
        ),
        (
            "permission=reports.manage&cursor=1.00000000-0000-0000-0000-000000000000",
            "invalid_query",
        ),
    ] {
        let response = app
            .get(&format!("/api/v1/identities?{query}"), &admin)
            .await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(response.error_code(), code, "{query}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn shows_the_system_status_to_holders_of_system_view(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    let member = app.member("bob").await;
    let observer = app.member("carol").await;
    let observers = app.create_role(&admin, "Observers", &["system.view"]).await;
    app.assign(&admin, observer.identity_id, &observers).await;

    let denied = app.get("/api/v1/instance/status", &member).await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    assert_eq!(denied.error_code(), "permission_denied");

    sqlx::query(
        "INSERT INTO redaction_register_outbox (entry_id, kind, attempts, available_at)
         VALUES (gen_random_uuid(), 'redaction', 5, now() - interval '1 hour'),
                (gen_random_uuid(), 'redaction', 0, now() - interval '2 hours')",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO media_blob_deletions (sha256, generation, byte_size, next_attempt_at, attempts)
         VALUES (sha256('quarantined'::bytea), gen_random_uuid(), 3, now() + interval '1 day', 0),
                (sha256('stuck'::bytea), gen_random_uuid(), 3, now() + interval '1 hour', 8)",
    )
    .execute(&app.pool)
    .await
    .unwrap();

    let status = app.get("/api/v1/instance/status", &observer).await;
    assert_eq!(status.status, StatusCode::OK, "{}", status.body);
    assert_eq!(status.cache_control.as_deref(), Some("no-store"));
    let body = &status.body;
    assert!(body["checked_at"].as_str().unwrap().ends_with('Z'));
    assert_eq!(body["database"], json!({ "state": "ok" }));
    assert_eq!(
        body["search"],
        json!({ "state": "disabled", "lag_seconds": null })
    );
    assert_eq!(body["register"], json!({ "state": "unavailable" }));
    let queues = body["queues"].as_array().unwrap();
    let names: Vec<&str> = queues
        .iter()
        .map(|queue| queue["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "email_verification",
            "password_reset",
            "media_processing",
            "media_deletion",
            "redaction_register"
        ]
    );
    let queue = |name: &str| {
        queues
            .iter()
            .find(|queue| queue["name"] == name)
            .unwrap()
            .clone()
    };
    assert_eq!(
        queue("media_deletion"),
        json!({ "name": "media_deletion", "pending": 1, "oldest_age_seconds": null, "state": "failing" })
    );
    let register = queue("redaction_register");
    assert_eq!(register["pending"], 2);
    assert_eq!(register["state"], "failing");
    let overdue = register["oldest_age_seconds"].as_i64().unwrap();
    assert!((7199..7300).contains(&overdue), "{overdue}");
    for name in ["email_verification", "password_reset"] {
        assert_eq!(
            queue(name),
            json!({ "name": name, "pending": null, "oldest_age_seconds": null, "state": "disabled" })
        );
    }
    assert_eq!(
        queue("media_processing"),
        json!({ "name": "media_processing", "pending": 0, "oldest_age_seconds": null, "state": "ok" })
    );
    assert!(!body.to_string().contains("example.com"));
}

fn usernames(response: &ApiResponse) -> Vec<&str> {
    response.body["identities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|identity| identity["username"].as_str().unwrap())
        .collect()
}

#[sqlx::test(migrations = "../migrations")]
async fn finds_identities_by_username_prefix(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.administrator("alice").await;
    let handler = app.member("jane_a").await;
    app.register("janeb").await;
    sqlx::query(
        "INSERT INTO identities (id, kind, username)
         VALUES (gen_random_uuid(), 'bot', 'jane.bot')",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    let role = app
        .create_role(&admin, "Handlers", &["reports.manage"])
        .await;
    app.assign(&admin, handler.identity_id, &role).await;

    let found = app.get("/api/v1/identities?query=JANE", &handler).await;
    assert_eq!(found.status, StatusCode::OK, "{}", found.body);
    assert_eq!(found.cache_control.as_deref(), Some("no-store"));
    let mut names = usernames(&found);
    names.sort_unstable();
    assert_eq!(names, ["jane.bot", "jane_a", "janeb"]);
    assert!(!found.body.to_string().contains("example.com"));
    assert_eq!(found.body["identities"][0]["restricted"], json!(null));

    let underscore = app.get("/api/v1/identities?query=jane_", &admin).await;
    let created_at = underscore.body["identities"][0]["created_at"].clone();
    assert!(created_at.is_string());
    assert_eq!(
        underscore.body,
        json!({ "identities": [{
            "id": handler.identity_id,
            "username": "jane_a",
            "display_name": "jane_a",
            "kind": "user",
            "verified": true,
            "restricted": false,
            "created_at": created_at
        }], "next_cursor": null })
    );
    let unverified = app.get("/api/v1/identities?query=janeb", &admin).await;
    assert_eq!(unverified.body["identities"][0]["verified"], false);
    let bot = app.get("/api/v1/identities?query=jane.", &admin).await;
    assert_eq!(bot.body["identities"][0]["kind"], "bot");
    assert_eq!(bot.body["identities"][0]["verified"], true);
    assert_eq!(bot.body["identities"][0]["display_name"], "jane.bot");
    for unmatched in ["%25", "%5C", "%25jane", "_", "ane"] {
        let path = format!("/api/v1/identities?query={unmatched}");
        let response = app.get(&path, &admin).await;
        assert_eq!(response.status, StatusCode::OK, "{unmatched}");
        assert!(usernames(&response).is_empty(), "{unmatched}");
    }

    let limited = app
        .get("/api/v1/identities?query=jane&limit=2", &admin)
        .await;
    assert_eq!(usernames(&limited).len(), 2);
    for (query, expected) in [
        ("permission=reports.manage", vec!["alice", "jane_a"]),
        ("query=&permission=reports.manage", vec!["alice", "jane_a"]),
        ("query=ja&permission=reports.manage", vec!["jane_a"]),
    ] {
        let path = format!("/api/v1/identities?{query}");
        let assignable = app.get(&path, &handler).await;
        assert_eq!(usernames(&assignable), expected, "{query}");
    }

    let moderator = app.member("bob").await;
    let moderators = app
        .create_role(&admin, "Moderators", &["accounts.restrict"])
        .await;
    app.assign(&admin, moderator.identity_id, &moderators).await;
    sqlx::query(
        "INSERT INTO account_restrictions (id, identity_id, reason, created_by)
         VALUES (gen_random_uuid(), $1, 'Repeated spam', $2)",
    )
    .bind(handler.identity_id)
    .bind(moderator.identity_id)
    .execute(&app.pool)
    .await
    .unwrap();
    let restricted = app.get("/api/v1/identities?query=jane_", &moderator).await;
    assert_eq!(restricted.status, StatusCode::OK, "{}", restricted.body);
    assert_eq!(restricted.body["identities"][0]["restricted"], true);
    let holders = app
        .get("/api/v1/identities?permission=reports.manage", &moderator)
        .await;
    assert_eq!(holders.status, StatusCode::FORBIDDEN);
    let assignable = app
        .get("/api/v1/identities?permission=reports.manage", &admin)
        .await;
    assert_eq!(usernames(&assignable), ["alice"]);

    let too_long = format!("query={}", "a".repeat(33));
    for query in [
        "query=a%00",
        &too_long,
        "query=ja&limit=0",
        "query=ja&permission=roles.manage",
        "permission=nope",
        "limit=101",
    ] {
        let response = app
            .get(&format!("/api/v1/identities?{query}"), &admin)
            .await;
        assert_eq!(response.status, StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(response.error_code(), "invalid_query", "{query}");
    }
}
