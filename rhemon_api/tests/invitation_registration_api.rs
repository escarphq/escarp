// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

use std::{
    io::{self, Write},
    net::SocketAddr,
    num::NonZeroUsize,
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{
        HeaderMap, Request, StatusCode,
        header::{CACHE_CONTROL, CONTENT_TYPE, RETRY_AFTER, SET_COOKIE},
    },
};
use http_body_util::BodyExt;
use rhemon_api::{
    accounts::{
        EmailVerificationLimits, IdentityId, RecipientHashKey, clean_up_registrations,
        confirm_email_verification, issue_email_verification,
    },
    app::build_router,
    client_ip::TrustedProxies,
    config::{ArticleConfig, EmailVerificationConfig, RegistrationConfig, SessionConfig},
    instance::{Invitation, InvitationError, revoke_invitation},
    state::AppState,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Postgres, Transaction};
use tokio::task::JoinSet;
use tower::ServiceExt;
use uuid::Uuid;

const CLIENT: &str = "198.51.100.7";
const PASSWORD: &str = "correct horse battery staple";
const CODE: &str = "RHMN-0123A-BCDEF-GHJKM-NPQRS";
const OTHER_CODE: &str = "RHMN-ZZZZZ-YYYYY-XXXXX-WWWWW";
const UNKNOWN_CODE: &str = "RHMN-99999-99999-99999-99999";
const HOUR: Duration = Duration::from_secs(3600);
const TIMEOUT: Duration = Duration::from_secs(30);
const CHECK_LIMIT: usize = 20;
const RACE_ROUNDS: u32 = 10;
const RACE_STAGGER: Duration = Duration::from_millis(5);
const TAKEOVERS: u32 = 4;

struct ApiResponse {
    status: StatusCode,
    headers: HeaderMap,
    body: Value,
}

impl ApiResponse {
    fn code(&self) -> &str {
        self.body["error"]["code"].as_str().unwrap_or_default()
    }
}

#[derive(Clone)]
struct TestApp {
    router: Router,
    pool: PgPool,
}

impl TestApp {
    fn new(pool: PgPool) -> Self {
        Self::with_registration(pool, RegistrationConfig::default())
    }

    fn with_registration(pool: PgPool, registration: RegistrationConfig) -> Self {
        let registration = RegistrationConfig {
            rate_limit_requests: 1_000,
            ..registration
        };
        let router = build_router(AppState::new(
            pool.clone(),
            &registration,
            &EmailVerificationConfig::default(),
            &SessionConfig::default(),
            &ArticleConfig::default(),
            TrustedProxies::default(),
            None,
        ));
        Self { router, pool }
    }

    async fn post_from(&self, client: &str, path: &str, body: &Value) -> ApiResponse {
        let mut request = Request::post(path)
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let peer = SocketAddr::new(client.parse().unwrap(), 50_000);
        request.extensions_mut().insert(ConnectInfo(peer));
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        ApiResponse {
            status,
            headers,
            body: serde_json::from_slice(&bytes).unwrap(),
        }
    }

    async fn check(&self, code: &str) -> ApiResponse {
        self.post_from(
            CLIENT,
            "/api/v1/invitations/check",
            &json!({ "code": code }),
        )
        .await
    }

    async fn register(&self, username: &str, email: &str, code: Option<&str>) -> ApiResponse {
        let body = json!({
            "username": username,
            "email": email,
            "password": PASSWORD,
            "invitation_code": code,
        });
        self.post_from(CLIENT, "/api/v1/auth/register", &body).await
    }

    async fn join(&self, username: &str, code: &str) -> ApiResponse {
        self.register(username, &format!("{username}@example.com"), Some(code))
            .await
    }

    async fn accept(&self, username: &str, code: &str) -> IdentityId {
        let response = self.join(username, code).await;
        assert_eq!(response.status, StatusCode::ACCEPTED, "{}", response.body);
        self.identity(username).await.unwrap()
    }

    async fn identity(&self, username: &str) -> Option<IdentityId> {
        sqlx::query_scalar("SELECT id FROM identities WHERE username = $1")
            .bind(username)
            .fetch_optional(&self.pool)
            .await
            .unwrap()
    }

    async fn set_registration(&self, mode: &str) {
        sqlx::query("UPDATE instance_settings SET registration = $1")
            .bind(mode)
            .execute(&self.pool)
            .await
            .unwrap();
    }

    async fn invite(&self, code: &str) -> Uuid {
        self.insert_invitation(code, None, None).await
    }

    async fn invite_personally(&self, code: &str, normalized_email: &str) -> Uuid {
        self.insert_invitation(code, Some(normalized_email), None)
            .await
    }

    async fn insert_invitation(&self, code: &str, email: Option<&str>, note: Option<&str>) -> Uuid {
        let id = Uuid::now_v7();
        let kind = if email.is_some() {
            "personal"
        } else {
            "transferable"
        };
        sqlx::query(
            "INSERT INTO instance_invitations
                 (id, code_hash, kind, email_address, normalized_email_address, note, created_at)
             VALUES ($1, $2, $3, $4, $4, $5, now() - interval '1 year')",
        )
        .bind(id)
        .bind(hash_code(code))
        .bind(kind)
        .bind(email)
        .bind(note)
        .execute(&self.pool)
        .await
        .unwrap();
        id
    }

    async fn invitation_state(&self, id: Uuid) -> InvitationState {
        sqlx::query_as(
            "SELECT redeemed_at IS NOT NULL AS redeemed, redeemed_by,
                    email_address IS NOT NULL OR normalized_email_address IS NOT NULL
                        OR note IS NOT NULL AS has_personal_data,
                    personal_data_erased_at IS NOT NULL AS erased
             FROM instance_invitations WHERE id = $1",
        )
        .bind(id)
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }

    async fn admission(&self, identity: IdentityId) -> Option<(String, Option<Uuid>)> {
        sqlx::query_as(
            "SELECT source, invitation_id FROM instance_admissions WHERE identity_id = $1",
        )
        .bind(identity)
        .fetch_optional(&self.pool)
        .await
        .unwrap()
    }

    async fn count_accounts_and_admissions(&self) -> (i64, i64) {
        sqlx::query_as(
            "SELECT (SELECT count(*) FROM identities), (SELECT count(*) FROM instance_admissions)",
        )
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }

    async fn invitation_end(&self, id: Uuid) -> (bool, Option<IdentityId>) {
        sqlx::query_as(
            "SELECT revoked_at IS NOT NULL, redeemed_by FROM instance_invitations WHERE id = $1",
        )
        .bind(id)
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }

    async fn count_admissions_through_revoked_invitations(&self) -> i64 {
        sqlx::query_scalar(
            "SELECT count(*) FROM instance_admissions
             JOIN instance_invitations
               ON instance_invitations.id = instance_admissions.invitation_id
             WHERE instance_invitations.revoked_at IS NOT NULL",
        )
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }

    async fn race_registration_against_revocation(
        &self,
        username: &str,
        code: &str,
        invitation: Uuid,
        delay: Duration,
    ) -> (ApiResponse, Result<Invitation, InvitationError>) {
        let revocation = tokio::spawn({
            let pool = self.pool.clone();
            async move {
                tokio::time::sleep(delay).await;
                revoke_invitation(&pool, None, invitation).await
            }
        });
        let response = self.join(username, code).await;
        (response, revocation.await.unwrap())
    }

    async fn expire_registration(&self, identity: IdentityId) {
        sqlx::query(
            "UPDATE users SET verification_deadline = now() - interval '1 second' WHERE id = $1",
        )
        .bind(identity)
        .execute(&self.pool)
        .await
        .unwrap();
    }

    async fn change_invitation(&self, id: Uuid, change: InvitationChange) {
        let mut transaction = self.pool.begin().await.unwrap();
        change.apply(&mut transaction, id).await;
        transaction.commit().await.unwrap();
    }

    async fn issue_token(&self, identity: IdentityId) -> String {
        issue_email_verification(
            &self.pool,
            identity,
            &EmailVerificationLimits {
                per_recipient: 10,
                per_account: 10,
                window: HOUR,
            },
            &RecipientHashKey::from_hex(&"5e".repeat(32)).unwrap(),
            HOUR,
        )
        .await
        .unwrap()
        .token
        .as_str()
        .to_owned()
    }

    async fn verify(&self, identity: IdentityId) {
        let token = self.issue_token(identity).await;
        confirm_email_verification(&self.pool, &token)
            .await
            .unwrap();
    }

    async fn clean_up(&self) -> (u64, u64) {
        let cleanup = tokio::time::timeout(TIMEOUT, clean_up_registrations(&self.pool, HOUR))
            .await
            .unwrap()
            .unwrap();
        (cleanup.registrations, cleanup.erased_invitations)
    }

    async fn wait_until_blocked(&self) {
        let waiting = async {
            loop {
                let blocked: bool = sqlx::query_scalar(
                    "SELECT EXISTS (
                         SELECT 1 FROM pg_stat_activity
                         WHERE datname = current_database() AND wait_event_type = 'Lock'
                     )",
                )
                .fetch_one(&self.pool)
                .await
                .unwrap();
                if blocked {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(TIMEOUT, waiting).await.unwrap();
    }
}

#[derive(Debug, PartialEq, sqlx::FromRow)]
struct InvitationState {
    redeemed: bool,
    redeemed_by: Option<IdentityId>,
    has_personal_data: bool,
    erased: bool,
}

#[derive(Clone, Copy)]
enum InvitationChange {
    Expire,
    Revoke,
}

impl InvitationChange {
    async fn apply(self, transaction: &mut Transaction<'_, Postgres>, id: Uuid) {
        let query = match self {
            Self::Expire => {
                "UPDATE instance_invitations SET expires_at = now() - interval '1 minute'
                 WHERE id = $1"
            }
            Self::Revoke => "UPDATE instance_invitations SET revoked_at = now() WHERE id = $1",
        };
        sqlx::query(query)
            .bind(id)
            .execute(&mut **transaction)
            .await
            .unwrap();
    }
}

fn hash_code(code: &str) -> Vec<u8> {
    let symbols = code.strip_prefix("RHMN").unwrap().replace('-', "");
    Sha256::digest(symbols.as_bytes()).to_vec()
}

fn assert_rejected(response: &ApiResponse, status: StatusCode, code: &str) {
    assert_eq!(
        (response.status, response.code()),
        (status, code),
        "{}",
        response.body
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn checking_reveals_only_kind_and_expiry_and_consumes_nothing(pool: PgPool) {
    let app = TestApp::new(pool);
    let personal = app
        .insert_invitation(CODE, Some("jane@example.com"), Some("met at the library"))
        .await;
    app.invite(OTHER_CODE).await;
    sqlx::query(
        "UPDATE instance_invitations SET expires_at = '2100-01-02T03:04:05Z' WHERE id = $1",
    )
    .bind(personal)
    .execute(&app.pool)
    .await
    .unwrap();

    for mode in ["open", "invitation_only", "closed"] {
        app.set_registration(mode).await;
        let response = app.check(CODE).await;
        assert_eq!(response.status, StatusCode::OK);
        assert_eq!(
            response.body,
            json!({ "kind": "personal", "expires_at": "2100-01-02T03:04:05Z" })
        );
        let cache_control = response.headers[CACHE_CONTROL].to_str().unwrap();
        assert!(cache_control.contains("no-store"));
    }
    let typed = app.check(" rhmn zzzzz yyyyy xxxxx wwwww ").await;
    assert_eq!(
        typed.body,
        json!({ "kind": "transferable", "expires_at": null })
    );

    assert!(!app.invitation_state(personal).await.redeemed);
    app.set_registration("invitation_only").await;
    app.accept("jane", CODE).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn checking_names_why_an_invitation_is_unusable(pool: PgPool) {
    let app = TestApp::new(pool);
    for malformed in ["", "RHMN-0123A", "not a code", &"0".repeat(5_000)] {
        assert_rejected(
            &app.check(malformed).await,
            StatusCode::BAD_REQUEST,
            "invitation_invalid",
        );
    }
    let unknown = app.check(UNKNOWN_CODE).await;
    assert_rejected(&unknown, StatusCode::BAD_REQUEST, "invitation_invalid");
    assert!(!unknown.body.to_string().contains("99999"));
    for body in [json!({}), json!({ "code": 5 }), json!([])] {
        let response = app
            .post_from(CLIENT, "/api/v1/invitations/check", &body)
            .await;
        assert_rejected(&response, StatusCode::BAD_REQUEST, "invalid_request_body");
    }

    let invitation = app.invite(CODE).await;
    let jane = app.accept("jane", CODE).await;
    let pending = app.check(CODE).await;
    assert_rejected(&pending, StatusCode::CONFLICT, "invitation_redeemed");
    app.verify(jane).await;
    let redeemed = app.check(CODE).await;
    assert_rejected(&redeemed, StatusCode::CONFLICT, "invitation_redeemed");
    assert_eq!(
        app.invitation_state(invitation).await.redeemed_by,
        Some(jane)
    );

    let ended = app.invite(OTHER_CODE).await;
    for (change, expected) in [
        (InvitationChange::Expire, "invitation_expired"),
        (InvitationChange::Revoke, "invitation_revoked"),
    ] {
        app.change_invitation(ended, change).await;
        assert_rejected(&app.check(OTHER_CODE).await, StatusCode::CONFLICT, expected);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_checks_per_client_address(pool: PgPool) {
    let app = TestApp::new(pool);
    app.invite(CODE).await;
    for _ in 0..CHECK_LIMIT {
        assert_eq!(app.check(CODE).await.status, StatusCode::OK);
    }

    let limited = app.check(CODE).await;

    assert_rejected(&limited, StatusCode::TOO_MANY_REQUESTS, "rate_limited");
    assert!(limited.headers.contains_key(RETRY_AFTER));
    let other_client = app
        .post_from(
            "198.51.100.8",
            "/api/v1/invitations/check",
            &json!({ "code": CODE }),
        )
        .await;
    assert_eq!(other_client.status, StatusCode::OK);
    app.accept("jane", CODE).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn open_registration_admits_only_accounts_with_an_invitation(pool: PgPool) {
    let app = TestApp::new(pool);
    let invitation = app.invite(CODE).await;

    let without = app.register("john", "john@example.com", None).await;
    let jane = app.accept("jane", CODE).await;

    assert_eq!(without.status, StatusCode::ACCEPTED);
    assert_eq!(without.body, json!({ "status": "pending_verification" }));
    let john = app.identity("john").await.unwrap();
    assert_eq!(app.admission(john).await, None);
    assert_eq!(
        app.admission(jane).await,
        Some(("invitation".to_owned(), Some(invitation)))
    );
    assert_eq!(
        app.invitation_state(invitation).await.redeemed_by,
        Some(jane)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn registration_never_ignores_an_unusable_code(pool: PgPool) {
    let app = TestApp::new(pool);
    app.invite(CODE).await;
    app.accept("jane", CODE).await;
    let ended = app.invite(OTHER_CODE).await;

    for mode in ["open", "invitation_only"] {
        app.set_registration(mode).await;
        for invalid in ["", "nonsense", UNKNOWN_CODE] {
            assert_rejected(
                &app.join("john", invalid).await,
                StatusCode::BAD_REQUEST,
                "invitation_invalid",
            );
        }
        assert_rejected(
            &app.join("john", CODE).await,
            StatusCode::CONFLICT,
            "invitation_redeemed",
        );
    }
    for (change, expected) in [
        (InvitationChange::Expire, "invitation_expired"),
        (InvitationChange::Revoke, "invitation_revoked"),
    ] {
        app.change_invitation(ended, change).await;
        assert_rejected(
            &app.join("john", OTHER_CODE).await,
            StatusCode::CONFLICT,
            expected,
        );
    }
    assert_eq!(app.count_accounts_and_admissions().await, (1, 1));
}

#[sqlx::test(migrations = "../migrations")]
async fn invitation_only_registration_requires_a_code_and_hides_usernames(pool: PgPool) {
    let app = TestApp::new(pool);
    app.register("taken", "taken@example.com", None).await;
    app.set_registration("invitation_only").await;

    for username in ["taken", "free"] {
        assert_rejected(
            &app.register(username, "jane@example.com", None).await,
            StatusCode::FORBIDDEN,
            "invitation_required",
        );
        assert_rejected(
            &app.join(username, UNKNOWN_CODE).await,
            StatusCode::BAD_REQUEST,
            "invitation_invalid",
        );
    }

    app.invite(CODE).await;
    assert_rejected(
        &app.join("taken", CODE).await,
        StatusCode::CONFLICT,
        "username_taken",
    );
    let free = app.accept("free", CODE).await;
    assert!(app.admission(free).await.is_some());
}

#[sqlx::test(migrations = "../migrations")]
async fn closed_registration_rejects_everyone_and_keeps_codes(pool: PgPool) {
    let app = TestApp::new(pool);
    app.invite(CODE).await;
    app.set_registration("closed").await;

    for code in [None, Some(CODE), Some(UNKNOWN_CODE), Some("nonsense")] {
        assert_rejected(
            &app.register("jane", "jane@example.com", code).await,
            StatusCode::FORBIDDEN,
            "registration_closed",
        );
    }

    assert_eq!(app.count_accounts_and_admissions().await, (0, 0));
    app.set_registration("invitation_only").await;
    app.accept("jane", CODE).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn failed_registrations_leave_the_code_usable(pool: PgPool) {
    let app = TestApp::new(pool);
    app.register("taken", "taken@example.com", None).await;
    let invitation = app.invite(CODE).await;

    assert_rejected(
        &app.join("taken", CODE).await,
        StatusCode::CONFLICT,
        "username_taken",
    );
    let weak = json!({
        "username": "jane",
        "email": "jane@example.com",
        "password": "too short",
        "invitation_code": CODE,
    });
    assert_rejected(
        &app.post_from(CLIENT, "/api/v1/auth/register", &weak).await,
        StatusCode::BAD_REQUEST,
        "invalid_password",
    );

    assert!(!app.invitation_state(invitation).await.redeemed);
    assert_eq!(app.count_accounts_and_admissions().await, (1, 0));
    app.accept("jane", CODE).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn busy_password_hashing_leaves_the_code_usable(pool: PgPool) {
    let app = TestApp::with_registration(
        pool,
        RegistrationConfig {
            password_hashing_concurrency: NonZeroUsize::MIN,
            password_hashing_queue_limit: 0,
            ..RegistrationConfig::default()
        },
    );
    let attempts = [("jane", CODE), ("john", OTHER_CODE), ("jack", UNKNOWN_CODE)];
    for (_, code) in attempts {
        app.invite(code).await;
    }

    let [(jane, jane_code), (john, john_code), (jack, jack_code)] = attempts;
    let responses = tokio::join!(
        app.join(jane, jane_code),
        app.join(john, john_code),
        app.join(jack, jack_code),
    );

    let mut busy = 0;
    for (response, (username, code)) in [responses.0, responses.1, responses.2].iter().zip(attempts)
    {
        if response.status == StatusCode::SERVICE_UNAVAILABLE {
            busy += 1;
            assert_eq!(response.code(), "service_busy");
            app.accept(username, code).await;
        }
    }
    assert!(busy > 0);
    assert_eq!(app.count_accounts_and_admissions().await, (3, 3));
}

#[sqlx::test(migrations = "../migrations")]
async fn personal_invitations_only_fit_their_address(pool: PgPool) {
    let app = TestApp::new(pool);
    app.set_registration("invitation_only").await;
    let invitation = app.invite_personally(CODE, "jane@xn--bcher-kva.de").await;

    let mismatch = app.register("jane", "other@example.com", Some(CODE)).await;
    assert_rejected(&mismatch, StatusCode::CONFLICT, "invitation_email_mismatch");
    assert!(!mismatch.body.to_string().contains("kva"));
    assert!(!app.invitation_state(invitation).await.redeemed);

    let accepted = app.register("jane", " Jane@Bücher.DE ", Some(CODE)).await;
    assert_eq!(accepted.status, StatusCode::ACCEPTED, "{}", accepted.body);
    let jane = app.identity("jane").await.unwrap();
    assert!(app.admission(jane).await.is_some());
}

#[sqlx::test(migrations = "../migrations")]
async fn does_not_reveal_whether_an_invited_address_has_an_account(pool: PgPool) {
    let app = TestApp::new(pool);
    app.register("jane", "jane@example.com", None).await;
    let jane = app.identity("jane").await.unwrap();
    app.verify(jane).await;
    app.invite(CODE).await;
    app.invite_personally(OTHER_CODE, "jane@example.com").await;

    for (username, code) in [("john", CODE), ("jack", OTHER_CODE)] {
        let response = app.register(username, "jane@example.com", Some(code)).await;
        assert_eq!(response.status, StatusCode::ACCEPTED);
        assert_eq!(response.body, json!({ "status": "pending_verification" }));
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn parallel_registrations_redeem_a_code_once(pool: PgPool) {
    let app = TestApp::new(pool);
    app.set_registration("invitation_only").await;

    for (code, registrations) in [(CODE, 2), (OTHER_CODE, 12)] {
        let before = app.count_accounts_and_admissions().await;
        app.invite(code).await;
        let mut attempts = JoinSet::new();
        for number in 0..registrations {
            let app = app.clone();
            attempts.spawn(async move {
                app.join(&format!("reader{registrations}.{number}"), code)
                    .await
            });
        }
        let responses = attempts.join_all().await;

        let (accepted, rejected): (Vec<_>, Vec<_>) = responses
            .iter()
            .partition(|response| response.status == StatusCode::ACCEPTED);
        assert_eq!(accepted.len(), 1);
        for response in rejected {
            assert_rejected(response, StatusCode::CONFLICT, "invitation_redeemed");
        }
        assert_eq!(
            app.count_accounts_and_admissions().await,
            (before.0 + 1, before.1 + 1)
        );
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn a_mode_change_during_registration_wins(pool: PgPool) {
    let app = TestApp::new(pool);
    app.invite(CODE).await;

    for (mode, code, expected) in [
        ("closed", Some(CODE), "registration_closed"),
        ("invitation_only", None, "invitation_required"),
    ] {
        app.set_registration("open").await;
        let mut change = app.pool.begin().await.unwrap();
        sqlx::query("UPDATE instance_settings SET registration = $1")
            .bind(mode)
            .execute(&mut *change)
            .await
            .unwrap();
        let (response, ()) = tokio::join!(app.register("jane", "jane@example.com", code), async {
            app.wait_until_blocked().await;
            change.commit().await.unwrap();
        });
        assert_rejected(&response, StatusCode::FORBIDDEN, expected);
    }

    assert_eq!(app.count_accounts_and_admissions().await, (0, 0));
    app.accept("jane", CODE).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn an_invitation_change_during_registration_wins(pool: PgPool) {
    let app = TestApp::new(pool);
    for (code, change, expected) in [
        (CODE, InvitationChange::Revoke, "invitation_revoked"),
        (OTHER_CODE, InvitationChange::Expire, "invitation_expired"),
    ] {
        let invitation = app.invite(code).await;
        let mut transaction = app.pool.begin().await.unwrap();
        change.apply(&mut transaction, invitation).await;
        let (response, ()) = tokio::join!(app.join("jane", code), async {
            app.wait_until_blocked().await;
            transaction.commit().await.unwrap();
        });
        assert_rejected(&response, StatusCode::CONFLICT, expected);
        assert!(!app.invitation_state(invitation).await.redeemed);
    }
    assert_eq!(app.count_accounts_and_admissions().await, (0, 0));
}

#[sqlx::test(migrations = "../migrations")]
async fn cleanup_releases_the_invitation_of_an_expired_registration(pool: PgPool) {
    let app = TestApp::new(pool);
    let invitation = app.invite_personally(CODE, "jane@example.com").await;
    let jane = app.accept("jane", CODE).await;

    assert_eq!(app.clean_up().await, (0, 0));
    assert!(app.invitation_state(invitation).await.redeemed);
    app.expire_registration(jane).await;
    assert_eq!(app.clean_up().await, (1, 0));

    assert_eq!(
        app.invitation_state(invitation).await,
        InvitationState {
            redeemed: false,
            redeemed_by: None,
            has_personal_data: true,
            erased: false,
        }
    );
    assert_eq!(app.count_accounts_and_admissions().await, (0, 0));
    app.accept("jane", CODE).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn reclaiming_a_username_releases_its_invitation(pool: PgPool) {
    let app = TestApp::new(pool);
    let released = app.invite(CODE).await;
    let expired = app.accept("jane", CODE).await;
    app.expire_registration(expired).await;

    let response = app.register("jane", "new@example.com", None).await;

    assert_eq!(response.status, StatusCode::ACCEPTED);
    let successor = app.identity("jane").await.unwrap();
    assert_ne!(successor, expired);
    assert_eq!(app.admission(successor).await, None);
    assert!(!app.invitation_state(released).await.redeemed);
    app.accept("john", CODE).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn a_code_held_by_an_expired_registration_is_usable_before_cleanup(pool: PgPool) {
    let app = TestApp::new(pool);
    app.set_registration("invitation_only").await;
    let invitation = app.invite(CODE).await;
    let expired = app.accept("jane", CODE).await;
    app.expire_registration(expired).await;

    assert_eq!(app.check(CODE).await.status, StatusCode::OK);
    assert_eq!(app.identity("jane").await, Some(expired));
    let john = app.accept("john", CODE).await;

    assert_eq!(app.identity("jane").await, None);
    assert_eq!(app.count_accounts_and_admissions().await, (1, 1));
    assert_eq!(
        app.invitation_state(invitation).await.redeemed_by,
        Some(john)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn a_failed_takeover_keeps_the_expired_registration(pool: PgPool) {
    let app = TestApp::new(pool);
    app.register("taken", "taken@example.com", None).await;
    let invitation = app.invite(CODE).await;
    let expired = app.accept("jane", CODE).await;
    app.expire_registration(expired).await;

    assert_rejected(
        &app.join("taken", CODE).await,
        StatusCode::CONFLICT,
        "username_taken",
    );

    assert_eq!(app.identity("jane").await, Some(expired));
    assert_eq!(
        app.invitation_state(invitation).await.redeemed_by,
        Some(expired)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn a_released_invitation_still_expires(pool: PgPool) {
    let app = TestApp::new(pool);
    let invitation = app.invite(CODE).await;
    let expired = app.accept("jane", CODE).await;
    app.change_invitation(invitation, InvitationChange::Expire)
        .await;
    app.expire_registration(expired).await;

    for _ in 0..2 {
        assert_rejected(
            &app.join("john", CODE).await,
            StatusCode::CONFLICT,
            "invitation_expired",
        );
        app.clean_up().await;
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn a_withdrawn_admission_keeps_the_invitation_used(pool: PgPool) {
    let app = TestApp::new(pool);
    let invitation = app.invite(CODE).await;
    let jane = app.accept("jane", CODE).await;
    sqlx::query("DELETE FROM instance_admissions WHERE identity_id = $1")
        .bind(jane)
        .execute(&app.pool)
        .await
        .unwrap();
    app.expire_registration(jane).await;

    assert_rejected(
        &app.join("john", CODE).await,
        StatusCode::CONFLICT,
        "invitation_redeemed",
    );
    assert_eq!(app.clean_up().await, (1, 0));

    let state = app.invitation_state(invitation).await;
    assert_eq!((state.redeemed, state.redeemed_by), (true, None));
    assert_rejected(
        &app.check(CODE).await,
        StatusCode::CONFLICT,
        "invitation_redeemed",
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn a_withdrawal_during_cleanup_keeps_the_invitation_used(pool: PgPool) {
    let app = TestApp::new(pool);
    let invitation = app.invite(CODE).await;
    let jane = app.accept("jane", CODE).await;
    app.expire_registration(jane).await;
    let mut withdrawal = app.pool.begin().await.unwrap();
    sqlx::query("DELETE FROM instance_admissions WHERE identity_id = $1")
        .bind(jane)
        .execute(&mut *withdrawal)
        .await
        .unwrap();

    let (cleaned, ()) = tokio::join!(app.clean_up(), async {
        app.wait_until_blocked().await;
        withdrawal.commit().await.unwrap();
    });

    assert_eq!(cleaned, (1, 0));
    let state = app.invitation_state(invitation).await;
    assert_eq!((state.redeemed, state.redeemed_by), (true, None));
}

#[sqlx::test(migrations = "../migrations")]
async fn verification_wins_against_a_concurrent_release(pool: PgPool) {
    let app = TestApp::new(pool);
    let invitation = app.invite(CODE).await;
    let jane = app.accept("jane", CODE).await;
    app.expire_registration(jane).await;
    let mut verification = app.pool.begin().await.unwrap();
    for query in [
        "SELECT 1 FROM users WHERE id = $1 FOR UPDATE",
        "UPDATE user_emails SET verified_at = now() WHERE user_id = $1",
        "UPDATE users SET verification_deadline = NULL WHERE id = $1",
    ] {
        sqlx::query(query)
            .bind(jane)
            .execute(&mut *verification)
            .await
            .unwrap();
    }

    assert_eq!(app.clean_up().await, (0, 0));
    let (response, ()) = tokio::join!(app.join("john", CODE), async {
        app.wait_until_blocked().await;
        verification.commit().await.unwrap();
    });

    assert_rejected(&response, StatusCode::CONFLICT, "invitation_redeemed");
    assert_eq!(app.clean_up().await, (0, 0));
    assert_eq!(app.count_accounts_and_admissions().await, (1, 1));
    assert_eq!(
        app.invitation_state(invitation).await.redeemed_by,
        Some(jane)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn verification_loses_cleanly_after_a_release(pool: PgPool) {
    let app = TestApp::new(pool);
    app.invite(CODE).await;
    let jane = app.accept("jane", CODE).await;
    let token = app.issue_token(jane).await;
    app.expire_registration(jane).await;
    let john = app.accept("john", CODE).await;

    let confirmation = confirm_email_verification(&app.pool, &token).await;

    assert!(confirmation.is_err());
    assert_eq!(app.count_accounts_and_admissions().await, (1, 1));
    assert!(app.admission(john).await.is_some());
}

#[sqlx::test(migrations = "../migrations")]
async fn crossed_takeovers_and_cleanup_do_not_deadlock(pool: PgPool) {
    let app = TestApp::new(pool);
    app.invite(CODE).await;
    app.invite(OTHER_CODE).await;
    let (mut jane_code, mut john_code) = (CODE, OTHER_CODE);
    app.accept("jane", jane_code).await;
    app.accept("john", john_code).await;

    for _ in 0..8 {
        for username in ["jane", "john"] {
            let identity = app.identity(username).await.unwrap();
            app.expire_registration(identity).await;
        }
        std::mem::swap(&mut jane_code, &mut john_code);
        let (jane, john, _) = tokio::join!(
            app.join("jane", jane_code),
            app.join("john", john_code),
            app.clean_up(),
        );
        assert_eq!(jane.status, StatusCode::ACCEPTED, "{}", jane.body);
        assert_eq!(john.status, StatusCode::ACCEPTED, "{}", john.body);
        assert_eq!(app.count_accounts_and_admissions().await, (2, 2));
    }
}

fn round_code(round: u32) -> String {
    format!("RHMN-{round:05}-BCDEF-GHJKM-NPQRS")
}

#[sqlx::test(migrations = "../migrations")]
async fn a_registration_racing_a_revocation_never_uses_a_revoked_invitation(pool: PgPool) {
    let app = TestApp::new(pool);

    for round in 0..RACE_ROUNDS {
        let code = round_code(round);
        let invitation = app.invite(&code).await;
        let username = format!("reader{round}");

        let (response, revocation) = app
            .race_registration_against_revocation(
                &username,
                &code,
                invitation,
                RACE_STAGGER * round,
            )
            .await;

        let registered = response.status == StatusCode::ACCEPTED;
        match revocation {
            Ok(_) if registered => {
                let reader = app.identity(&username).await.unwrap();
                assert_eq!(app.invitation_end(invitation).await, (true, None));
                assert_eq!(app.admission(reader).await, None);
            }
            Ok(_) => {
                assert_rejected(&response, StatusCode::CONFLICT, "invitation_revoked");
                assert_eq!(app.identity(&username).await, None);
                assert_eq!(app.invitation_end(invitation).await, (true, None));
            }
            Err(InvitationError::Redeemed) => {
                assert!(registered, "{}", response.body);
                let reader = app.identity(&username).await.unwrap();
                assert_eq!(app.invitation_end(invitation).await, (false, Some(reader)));
                assert_eq!(
                    app.admission(reader).await,
                    Some(("invitation".to_owned(), Some(invitation)))
                );
            }
            Err(error) => panic!("unexpected revocation error: {error}"),
        }
        assert_eq!(app.count_admissions_through_revoked_invitations().await, 0);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn a_takeover_racing_a_revocation_never_uses_a_revoked_invitation(pool: PgPool) {
    let app = TestApp::new(pool);

    for round in 0..RACE_ROUNDS {
        let code = round_code(round);
        let invitation = app.invite(&code).await;
        let holder = app.accept(&format!("holder{round}"), &code).await;
        app.expire_registration(holder).await;
        let username = format!("reader{round}");

        let (response, revocation) = app
            .race_registration_against_revocation(
                &username,
                &code,
                invitation,
                RACE_STAGGER * round,
            )
            .await;

        let registered = response.status == StatusCode::ACCEPTED;
        match revocation {
            Ok(_) if registered => {
                let reader = app.identity(&username).await.unwrap();
                assert_eq!(app.invitation_end(invitation).await, (true, None));
                assert_eq!(app.admission(reader).await, None);
                assert_eq!(app.identity(&format!("holder{round}")).await, None);
            }
            Ok(_) => {
                assert_rejected(&response, StatusCode::CONFLICT, "invitation_revoked");
                assert_eq!(app.identity(&username).await, None);
                assert_eq!(app.invitation_end(invitation).await, (true, None));
                assert_eq!(app.admission(holder).await, None);
            }
            Err(InvitationError::Redeemed) => {
                assert!(registered, "{}", response.body);
                let reader = app.identity(&username).await.unwrap();
                assert_eq!(app.invitation_end(invitation).await, (false, Some(reader)));
                assert_eq!(
                    app.admission(reader).await,
                    Some(("invitation".to_owned(), Some(invitation)))
                );
                assert_eq!(app.identity(&format!("holder{round}")).await, None);
            }
            Err(error) => panic!("unexpected revocation error: {error}"),
        }
        assert_eq!(app.count_admissions_through_revoked_invitations().await, 0);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn parallel_takeovers_and_cleanup_redeem_a_released_code_once(pool: PgPool) {
    let app = TestApp::new(pool);
    let invitation = app.invite(CODE).await;
    let mut holder = app.accept("holder", CODE).await;

    for round in 0..RACE_ROUNDS {
        app.expire_registration(holder).await;
        let mut attempts = JoinSet::new();
        for number in 0..TAKEOVERS {
            let app = app.clone();
            attempts.spawn(async move {
                let username = format!("taker{round}.{number}");
                let response = app.join(&username, CODE).await;
                (username, response)
            });
        }
        let cleanup = tokio::spawn({
            let app = app.clone();
            async move { app.clean_up().await }
        });
        let results = attempts.join_all().await;
        cleanup.await.unwrap();

        let (accepted, rejected): (Vec<_>, Vec<_>) = results
            .iter()
            .partition(|(_, response)| response.status == StatusCode::ACCEPTED);
        assert_eq!(accepted.len(), 1, "round {round}");
        for (_, response) in rejected {
            assert_rejected(response, StatusCode::CONFLICT, "invitation_redeemed");
        }
        let winner = app.identity(&accepted[0].0).await.unwrap();
        assert_eq!(app.count_accounts_and_admissions().await, (1, 1));
        assert_eq!(app.invitation_end(invitation).await, (false, Some(winner)));
        assert_eq!(
            app.admission(winner).await,
            Some(("invitation".to_owned(), Some(invitation)))
        );
        holder = winner;
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn removing_a_verified_account_never_releases_its_invitation(pool: PgPool) {
    let app = TestApp::new(pool);
    let invitation = app.invite(CODE).await;
    let jane = app.accept("jane", CODE).await;
    app.verify(jane).await;

    sqlx::query("DELETE FROM identities WHERE id = $1")
        .bind(jane)
        .execute(&app.pool)
        .await
        .unwrap();
    app.clean_up().await;

    let state = app.invitation_state(invitation).await;
    assert_eq!((state.redeemed, state.redeemed_by), (true, None));
    assert_rejected(
        &app.join("john", CODE).await,
        StatusCode::CONFLICT,
        "invitation_redeemed",
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn an_invited_account_still_has_to_verify_its_address(pool: PgPool) {
    let app = TestApp::new(pool);
    app.set_registration("invitation_only").await;
    app.invite(CODE).await;
    let jane = app.accept("jane", CODE).await;
    let credentials = json!({ "identifier": "jane", "password": PASSWORD });

    let before = app
        .post_from(CLIENT, "/api/v1/auth/login", &credentials)
        .await;
    assert_rejected(&before, StatusCode::FORBIDDEN, "email_not_verified");
    assert!(!before.headers.contains_key(SET_COOKIE));

    app.verify(jane).await;
    let after = app
        .post_from(CLIENT, "/api/v1/auth/login", &credentials)
        .await;
    assert_eq!(after.status, StatusCode::OK, "{}", after.body);
    assert!(app.admission(jane).await.is_some());
}

#[sqlx::test(migrations = "../migrations")]
async fn erases_personal_data_thirty_days_after_the_end(pool: PgPool) {
    let app = TestApp::new(pool);
    let numbered_code = |number: usize| format!("RHMN-{number:05}-AAAAA-AAAAA-AAAAA");
    let mut cases = Vec::new();
    for (number, (expires, redeemed, revoked, erased)) in [
        (None, None, None, false),
        (Some(1), None, None, false),
        (Some(-29), None, None, false),
        (Some(-31), None, None, true),
        (None, None, Some(-29), false),
        (None, None, Some(-31), true),
        (Some(1), None, Some(-31), true),
        (None, Some(-29), None, false),
        (None, Some(-31), None, true),
    ]
    .into_iter()
    .enumerate()
    {
        let code = numbered_code(number);
        let id = app
            .insert_invitation(&code, Some("jane@example.com"), Some("a note"))
            .await;
        sqlx::query(
            "UPDATE instance_invitations
             SET expires_at = now() + make_interval(days => $2),
                 redeemed_at = now() + make_interval(days => $3),
                 revoked_at = now() + make_interval(days => $4)
             WHERE id = $1",
        )
        .bind(id)
        .bind(expires)
        .bind(redeemed)
        .bind(revoked)
        .execute(&app.pool)
        .await
        .unwrap();
        cases.push((id, code, erased));
    }
    let noted = app.insert_invitation(CODE, None, Some("only a note")).await;
    let pending = app.accept("jane", CODE).await;
    sqlx::query(
        "UPDATE instance_invitations SET redeemed_at = now() - interval '31 days' WHERE id = $1",
    )
    .bind(noted)
    .execute(&app.pool)
    .await
    .unwrap();

    assert_eq!(app.clean_up().await, (0, 4));
    for (id, code, erased) in cases {
        let state = app.invitation_state(id).await;
        assert_eq!(state.erased, erased, "{code}");
        assert_eq!(state.has_personal_data, !erased, "{code}");
        if erased {
            let response = app.join("john", &code).await;
            assert_eq!(response.status, StatusCode::CONFLICT, "{code}");
        }
    }
    assert!(app.invitation_state(noted).await.has_personal_data);

    app.verify(pending).await;
    assert_eq!(app.clean_up().await, (0, 1));
    assert_eq!(app.clean_up().await, (0, 0));
    let state = app.invitation_state(noted).await;
    assert!(state.erased && !state.has_personal_data && state.redeemed);
}

#[sqlx::test(migrations = "../migrations")]
async fn erases_large_backlogs_in_batches(pool: PgPool) {
    let app = TestApp::new(pool);
    sqlx::query(
        "INSERT INTO instance_invitations (id, code_hash, kind, note, created_at, expires_at)
         SELECT gen_random_uuid(), sha256(number::text::bytea), 'transferable', 'note',
                now() - interval '60 days', now() - interval '40 days'
         FROM generate_series(1, 250) AS number",
    )
    .execute(&app.pool)
    .await
    .unwrap();

    assert_eq!(app.clean_up().await, (0, 250));
}

#[derive(Clone, Default)]
struct CapturedLogs(Arc<Mutex<Vec<u8>>>);

impl Write for CapturedLogs {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn captured_logs() -> &'static CapturedLogs {
    static LOGS: OnceLock<CapturedLogs> = OnceLock::new();
    LOGS.get_or_init(|| {
        let logs = CapturedLogs::default();
        let writer = logs.clone();
        tracing_subscriber::fmt()
            .with_max_level(tracing::Level::DEBUG)
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .init();
        logs
    })
}

#[sqlx::test(migrations = "../migrations")]
async fn logs_neither_codes_nor_addresses(pool: PgPool) {
    const LOGGED_CODE: &str = "RHMN-7Q7Q7-8W8W8-9E9E9-6R6R6";
    const LOGGED_ADDRESS: &str = "secret.reader@example.com";
    let logs = captured_logs();
    let app = TestApp::new(pool);
    let invitation = app.invite_personally(LOGGED_CODE, LOGGED_ADDRESS).await;

    app.check(LOGGED_CODE).await;
    app.register("logged", "secret.other@example.com", Some(LOGGED_CODE))
        .await;
    let accepted = app
        .register("logged", LOGGED_ADDRESS, Some(LOGGED_CODE))
        .await;
    assert_eq!(accepted.status, StatusCode::ACCEPTED);
    let identity = app.identity("logged").await.unwrap();
    app.expire_registration(identity).await;
    app.clean_up().await;
    app.change_invitation(invitation, InvitationChange::Revoke)
        .await;
    app.join("logged", LOGGED_CODE).await;

    let output = String::from_utf8(logs.0.lock().unwrap().clone()).unwrap();
    assert!(output.contains(&identity.as_uuid().to_string()));
    assert!(output.contains("/api/v1/invitations/check"));
    for secret in ["7Q7Q7", "7q7q7", "secret.reader", "secret.other"] {
        assert!(!output.contains(secret), "{secret} was logged");
    }
}
