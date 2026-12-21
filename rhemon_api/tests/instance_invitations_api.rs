// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

#[allow(dead_code)]
#[path = "common/moderation.rs"]
mod moderation;

use std::{collections::BTreeSet, net::SocketAddr};

use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{
        Method, Request, StatusCode,
        header::{CACHE_CONTROL, CONTENT_TYPE, COOKIE, RETRY_AFTER},
    },
};
use moderation::{ApiResponse, Session, TestApp, parse_id};
use rhemon_api::instance::{
    InvitationError, InvitationExpiry, InvitationFilter, NewInvitation, PageRequest,
    create_invitation, list_invitations, revoke_invitation,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const INVITATIONS: &str = "/api/v1/instance/invitations";
const PERMISSION: &str = "invitations.manage";
const APP_URL: &str = "https://rhemon.example";
const FAR_FUTURE: &str = "2199-01-31T12:00:00Z";
const ADDRESS: &str = "Invited.Reader@Example.com";
const NORMALIZED_ADDRESS: &str = "invited.reader@example.com";
const NOTE: &str = "For the reading circle";
const CREATIONS_PER_ACCOUNT: usize = 60;
const STATUSES: [&str; 5] = [
    "active",
    "pending_verification",
    "redeemed",
    "expired",
    "revoked",
];

fn invitation_path(id: Uuid) -> String {
    format!("{INVITATIONS}/{id}")
}

fn revocation_path(id: Uuid) -> String {
    format!("{INVITATIONS}/{id}/revoke")
}

fn id_of(response: &ApiResponse) -> Uuid {
    parse_id(&response.body["invitation"]["id"])
}

async fn manager(app: &TestApp, username: &str) -> Session {
    let session = app.sign_in(username).await;
    app.hold(&session, &[PERMISSION]).await;
    session
}

async fn create(app: &TestApp, actor: &Session, body: Value) -> ApiResponse {
    app.write(Method::POST, INVITATIONS, actor, body).await
}

async fn invite(app: &TestApp, actor: &Session) -> Uuid {
    id_of(
        &create(app, actor, json!({}))
            .await
            .expect(StatusCode::CREATED),
    )
}

async fn show(app: &TestApp, actor: &Session, id: Uuid) -> Value {
    app.read(&invitation_path(id), Some(actor))
        .await
        .expect(StatusCode::OK)
        .body["invitation"]
        .clone()
}

async fn revoke(app: &TestApp, actor: &Session, id: Uuid) -> ApiResponse {
    app.write(Method::POST, &revocation_path(id), actor, Value::Null)
        .await
}

async fn list(app: &TestApp, actor: &Session, query: &str) -> (Vec<Uuid>, Option<Uuid>) {
    let page = app
        .read(&format!("{INVITATIONS}{query}"), Some(actor))
        .await
        .expect(StatusCode::OK);
    let ids = page.body["invitations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|invitation| parse_id(&invitation["id"]))
        .collect();
    let next_cursor = &page.body["next_cursor"];
    let next = (!next_cursor.is_null()).then(|| parse_id(next_cursor));
    (ids, next)
}

async fn insert_account(app: &TestApp, username: &str, deadline: Option<&str>) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, 'user', $2)")
        .bind(id)
        .bind(username)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO users (id, verification_deadline)
         VALUES ($1, now() + $2::text::interval)",
    )
    .bind(id)
    .bind(deadline)
    .execute(&app.pool)
    .await
    .unwrap();
    id
}

async fn redeem(app: &TestApp, invitation: Uuid, account: Uuid) {
    sqlx::query(
        "UPDATE instance_invitations SET redeemed_at = now(), redeemed_by = $2 WHERE id = $1",
    )
    .bind(invitation)
    .bind(account)
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO instance_admissions (identity_id, source, invitation_id)
         VALUES ($1, 'invitation', $2)",
    )
    .bind(account)
    .bind(invitation)
    .execute(&app.pool)
    .await
    .unwrap();
}

async fn redeemed_invitation(
    app: &TestApp,
    actor: &Session,
    username: &str,
    deadline: Option<&str>,
) -> (Uuid, Uuid) {
    let invitation = invite(app, actor).await;
    let account = insert_account(app, username, deadline).await;
    redeem(app, invitation, account).await;
    (invitation, account)
}

async fn expire(app: &TestApp, invitation: Uuid) {
    sqlx::query(
        "UPDATE instance_invitations
         SET created_at = now() - interval '2 days', expires_at = now() - interval '1 day'
         WHERE id = $1",
    )
    .bind(invitation)
    .execute(&app.pool)
    .await
    .unwrap();
}

async fn withdraw_admission(app: &TestApp, account: Uuid) {
    sqlx::query("DELETE FROM instance_admissions WHERE identity_id = $1")
        .bind(account)
        .execute(&app.pool)
        .await
        .unwrap();
}

async fn delete_account(app: &TestApp, account: Uuid) {
    sqlx::query("DELETE FROM identities WHERE id = $1")
        .bind(account)
        .execute(&app.pool)
        .await
        .unwrap();
}

async fn is_admitted(app: &TestApp, account: Uuid) -> bool {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM instance_admissions WHERE identity_id = $1)")
        .bind(account)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

async fn count_invitations(app: &TestApp) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM instance_invitations")
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

async fn columns_containing(pool: &PgPool, needle: &[u8]) -> BTreeSet<String> {
    let columns: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT columns.table_name, columns.column_name, columns.data_type
         FROM information_schema.columns
         JOIN information_schema.tables USING (table_schema, table_name)
         WHERE table_schema = 'public' AND tables.table_type = 'BASE TABLE'
           AND columns.data_type IN
               ('text', 'character varying', 'character', 'bytea', 'json', 'jsonb', 'ARRAY')",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    assert!(columns.len() > 100);
    let mut found = BTreeSet::new();
    for (table, column, data_type) in columns {
        let bytes = if data_type == "bytea" {
            format!("\"{column}\"")
        } else {
            format!("convert_to(\"{column}\"::text, 'UTF8')")
        };
        let statement = format!(
            "SELECT EXISTS (SELECT 1 FROM \"{table}\" WHERE position($1::bytea IN {bytes}) > 0)"
        );
        let is_present: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(statement))
            .bind(needle)
            .fetch_one(pool)
            .await
            .unwrap();
        if is_present {
            found.insert(format!("{table}.{column}"));
        }
    }
    found
}

fn symbols_of(code: &str) -> String {
    code.strip_prefix("RHMN-").unwrap().replace('-', "")
}

#[sqlx::test(migrations = "../migrations")]
async fn only_the_permission_grants_access(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = manager(&app, "mona").await;
    let jane = app.sign_in("jane").await;
    let rita = app.sign_in("rita").await;
    app.hold(
        &rita,
        &["accounts.admit", "instance.configure", "roles.manage"],
    )
    .await;
    let id = invite(&app, &mona).await;
    let reads = [INVITATIONS.to_owned(), invitation_path(id)];
    let writes = [
        (INVITATIONS.to_owned(), json!({})),
        (revocation_path(id), Value::Null),
    ];

    for path in &reads {
        app.read(path, None)
            .await
            .expect_error(StatusCode::UNAUTHORIZED, "unauthenticated");
        for session in [&jane, &rita] {
            app.read(path, Some(session))
                .await
                .expect_error(StatusCode::FORBIDDEN, "permission_denied");
        }
        app.read(path, Some(&mona)).await.expect(StatusCode::OK);
    }
    for (path, body) in &writes {
        for session in [&jane, &rita] {
            app.write(Method::POST, path, session, body.clone())
                .await
                .expect_error(StatusCode::FORBIDDEN, "permission_denied");
        }
    }
    assert_eq!(count_invitations(&app).await, 1);

    sqlx::query(
        "INSERT INTO account_restrictions (id, identity_id, reason, created_by)
         VALUES ($1, $2, 'Repeated vandalism', gen_random_uuid())",
    )
    .bind(Uuid::now_v7())
    .bind(mona.user_id)
    .execute(&app.pool)
    .await
    .unwrap();
    for path in &reads {
        app.read(path, Some(&mona))
            .await
            .expect_error(StatusCode::FORBIDDEN, "permission_denied");
    }
    for (path, body) in &writes {
        app.write(Method::POST, path, &mona, body.clone())
            .await
            .expect_error(StatusCode::FORBIDDEN, "account_restricted");
    }
    assert_eq!(count_invitations(&app).await, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn writes_require_a_session_and_a_csrf_token(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = manager(&app, "mona").await;
    let id = invite(&app, &mona).await;

    for path in [INVITATIONS.to_owned(), revocation_path(id)] {
        for (cookie, status) in [
            (None, StatusCode::UNAUTHORIZED),
            (Some(&mona.cookie), StatusCode::FORBIDDEN),
        ] {
            let mut request = Request::post(&path).header(CONTENT_TYPE, "application/json");
            if let Some(cookie) = cookie {
                request = request.header(COOKIE, cookie);
            }
            let mut request = request.body(Body::from("{}")).unwrap();
            let peer: SocketAddr = "198.51.100.7:50000".parse().unwrap();
            request.extensions_mut().insert(ConnectInfo(peer));
            let response = app.router.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status(), status, "{path}");
        }
    }
    assert_eq!(count_invitations(&app).await, 1);
    assert_eq!(show(&app, &mona, id).await["status"], "active");
}

#[sqlx::test(migrations = "../migrations")]
async fn creates_personal_and_transferable_invitations(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = manager(&app, "mona").await;

    let personal = create(
        &app,
        &mona,
        json!({
            "email": ADDRESS,
            "expires_at": "2199-01-31T14:00:00+02:00",
            "note": format!(" {NOTE}\r\nSecond line ")
        }),
    )
    .await
    .expect(StatusCode::CREATED);
    let transferable = create(&app, &mona, json!({ "email": null }))
        .await
        .expect(StatusCode::CREATED);

    let invitation = &personal.body["invitation"];
    let id = id_of(&personal);
    assert_eq!(
        invitation,
        &json!({
            "id": id,
            "kind": "personal",
            "status": "active",
            "email": ADDRESS,
            "note": format!("{NOTE}\nSecond line"),
            "created_at": invitation["created_at"],
            "created_by": { "id": mona.id(), "username": "mona" },
            "expires_at": FAR_FUTURE,
            "redeemed_at": null,
            "account": null,
            "revoked_at": null,
            "revoked_by": null,
            "personal_data_erased_at": null
        })
    );
    assert!(invitation["created_at"].is_string());
    let normalized: String = sqlx::query_scalar(
        "SELECT normalized_email_address FROM instance_invitations WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(normalized, NORMALIZED_ADDRESS);

    let invitation = &transferable.body["invitation"];
    assert_eq!(invitation["kind"], "transferable");
    for field in ["email", "note", "expires_at"] {
        assert!(invitation[field].is_null(), "{field}");
    }

    for created in [&personal, &transferable] {
        let code = created.body["code"].as_str().unwrap();
        let link = created.body["link"].as_str().unwrap();
        let (address, fragment) = link.split_once('#').unwrap();
        assert!(address.ends_with("/invite"), "{address}");
        assert!(address.starts_with("http"), "{address}");
        assert_eq!(fragment, format!("code={code}"));
    }
    assert_ne!(personal.body["code"], transferable.body["code"]);

    delete_account(&app, mona.id()).await;
    let rita = manager(&app, "rita").await;
    assert!(show(&app, &rita, id).await["created_by"].is_null());
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_invitations(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = manager(&app, "mona").await;

    for body in [
        Value::Null,
        json!([]),
        json!({ "email": 1 }),
        json!({ "address": ADDRESS }),
        json!({ "code": "RHMN-0123A-BCDEF-GHJKM-NPQRS" }),
    ] {
        create(&app, &mona, body)
            .await
            .expect_error(StatusCode::BAD_REQUEST, "invalid_request_body");
    }
    for email in ["", " ", "invited", "invited@localhost", "a b@example.com"] {
        let rejected = create(&app, &mona, json!({ "email": email }))
            .await
            .expect_error(StatusCode::BAD_REQUEST, "invalid_email");
        assert_eq!(
            rejected.body["error"]["message"],
            "email address is invalid"
        );
    }
    let long_note = "a".repeat(501);
    for (field, value) in [
        ("expires_at", "2020-01-31T12:00:00Z"),
        ("expires_at", "2199-02-30T12:00:00Z"),
        ("expires_at", "2199-01-31"),
        ("expires_at", "tomorrow"),
        ("expires_at", ""),
        ("note", ""),
        ("note", " \u{200B} "),
        ("note", "\u{202E}hidden"),
        ("note", "null\0"),
        ("note", long_note.as_str()),
    ] {
        let rejected = create(&app, &mona, json!({ field: value }))
            .await
            .expect_error(StatusCode::BAD_REQUEST, "invalid_invitation");
        assert_eq!(
            rejected.body["error"]["details"],
            json!({ "field": field }),
            "{value:?}"
        );
    }
    assert_eq!(count_invitations(&app).await, 0);
    create(&app, &mona, json!({ "note": long_note[1..] }))
        .await
        .expect(StatusCode::CREATED);
}

#[sqlx::test(migrations = "../migrations")]
async fn reveals_the_code_once_and_stores_only_its_hash(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = manager(&app, "mona").await;
    let created = create(
        &app,
        &mona,
        json!({ "email": ADDRESS, "note": NOTE, "expires_at": FAR_FUTURE }),
    )
    .await
    .expect(StatusCode::CREATED);
    let id = id_of(&created);
    let code = created.body["code"].as_str().unwrap();
    let symbols = symbols_of(code);
    assert_eq!(symbols.len(), 20);

    let page = app
        .read(INVITATIONS, Some(&mona))
        .await
        .expect(StatusCode::OK);
    let one = app
        .read(&invitation_path(id), Some(&mona))
        .await
        .expect(StatusCode::OK);
    let revoked = revoke(&app, &mona, id).await.expect(StatusCode::OK);
    let hash = Sha256::digest(symbols.as_bytes());
    let hash_text = hash
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    for response in [&page, &one, &revoked] {
        assert!(response.body.get("code").is_none());
        assert!(response.body.get("link").is_none());
        let body = response.body.to_string();
        for secret in [code, symbols.as_str(), hash_text.as_str(), "code_hash"] {
            assert!(!body.contains(secret), "{body}");
        }
    }

    for secret in [code, symbols.as_str(), &symbols[..10], hash_text.as_str()] {
        assert_eq!(
            columns_containing(&app.pool, secret.as_bytes()).await,
            BTreeSet::new()
        );
    }
    let stored = |columns: &[&str]| -> BTreeSet<String> {
        columns
            .iter()
            .map(|column| format!("instance_invitations.{column}"))
            .collect()
    };
    assert_eq!(
        columns_containing(&app.pool, &hash).await,
        stored(&["code_hash"])
    );
    assert_eq!(
        columns_containing(&app.pool, ADDRESS.as_bytes()).await,
        stored(&["email_address"])
    );
    assert_eq!(
        columns_containing(&app.pool, NORMALIZED_ADDRESS.as_bytes()).await,
        stored(&["normalized_email_address"])
    );
    assert_eq!(
        columns_containing(&app.pool, NOTE.as_bytes()).await,
        stored(&["note"])
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn reports_and_filters_every_status(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = manager(&app, "mona").await;
    let active = invite(&app, &mona).await;
    let (pending, pending_account) =
        redeemed_invitation(&app, &mona, "pending", Some("1 day")).await;
    let (redeemed, redeemed_account) = redeemed_invitation(&app, &mona, "verified", None).await;
    let (orphaned, deleted_account) = redeemed_invitation(&app, &mona, "deleted", None).await;
    delete_account(&app, deleted_account).await;
    let expired = invite(&app, &mona).await;
    expire(&app, expired).await;
    let revoked = invite(&app, &mona).await;
    expire(&app, revoked).await;
    revoke(&app, &mona, revoked).await.expect(StatusCode::OK);
    let personal = id_of(
        &create(&app, &mona, json!({ "email": ADDRESS }))
            .await
            .expect(StatusCode::CREATED),
    );

    for (id, status, account) in [
        (active, "active", None),
        (
            pending,
            "pending_verification",
            Some((pending_account, "pending")),
        ),
        (redeemed, "redeemed", Some((redeemed_account, "verified"))),
        (orphaned, "redeemed", None),
        (expired, "expired", None),
        (revoked, "revoked", None),
        (personal, "active", None),
    ] {
        let invitation = show(&app, &mona, id).await;
        assert_eq!(invitation["status"], status);
        let account = account.map(|(id, username)| json!({ "id": id, "username": username }));
        assert_eq!(invitation["account"], json!(account), "{status}");
        let is_used = ["pending_verification", "redeemed"].contains(&status);
        assert_eq!(invitation["redeemed_at"].is_string(), is_used, "{status}");
        let is_revoked = status == "revoked";
        assert_eq!(invitation["revoked_at"].is_string(), is_revoked, "{status}");
        assert_eq!(invitation["revoked_by"].is_object(), is_revoked, "{status}");
    }

    let expected = [
        vec![personal, active],
        vec![pending],
        vec![orphaned, redeemed],
        vec![expired],
        vec![revoked],
    ];
    for (status, expected) in STATUSES.iter().zip(expected) {
        let found = list(&app, &mona, &format!("?status={status}")).await;
        assert_eq!(found, (expected, None), "{status}");
    }
    assert_eq!(
        list(&app, &mona, "").await.0,
        [
            personal, revoked, expired, orphaned, redeemed, pending, active
        ]
    );
    assert_eq!(list(&app, &mona, "?kind=personal").await.0, [personal]);
    assert_eq!(
        list(&app, &mona, "?kind=transferable&status=active")
            .await
            .0,
        [active]
    );
    let none = list(&app, &mona, "?kind=personal&status=expired").await;
    assert_eq!(none, (Vec::new(), None));
}

#[sqlx::test(migrations = "../migrations")]
async fn an_expired_registration_releases_its_invitation(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = manager(&app, "mona").await;
    let (released, _) = redeemed_invitation(&app, &mona, "released", Some("-1 minute")).await;
    let (outdated, _) = redeemed_invitation(&app, &mona, "outdated", Some("-1 minute")).await;
    expire(&app, outdated).await;
    let (withdrawn, account) =
        redeemed_invitation(&app, &mona, "withdrawn", Some("-1 minute")).await;
    withdraw_admission(&app, account).await;

    for (id, status) in [
        (released, "active"),
        (outdated, "expired"),
        (withdrawn, "pending_verification"),
    ] {
        let invitation = show(&app, &mona, id).await;
        assert_eq!(invitation["status"], status);
        let is_used = status == "pending_verification";
        assert_eq!(invitation["account"].is_object(), is_used, "{status}");
        assert_eq!(invitation["redeemed_at"].is_string(), is_used, "{status}");
        let found = list(&app, &mona, &format!("?status={status}")).await;
        assert_eq!(found, (vec![id], None));
    }

    delete_account(&app, account).await;
    assert_eq!(show(&app, &mona, withdrawn).await["status"], "redeemed");
}

#[sqlx::test(migrations = "../migrations")]
async fn pages_through_invitations(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = manager(&app, "mona").await;
    let mut created = Vec::new();
    for _ in 0..5 {
        created.push(invite(&app, &mona).await);
    }
    created.reverse();

    let (first, cursor) = list(&app, &mona, "?limit=2&status=active").await;
    assert_eq!(first, created[..2]);
    let cursor = cursor.unwrap();
    let (second, cursor) = list(
        &app,
        &mona,
        &format!("?limit=2&status=active&cursor={cursor}"),
    )
    .await;
    assert_eq!(second, created[2..4]);
    let cursor = cursor.unwrap();
    let last = list(&app, &mona, &format!("?limit=2&cursor={cursor}")).await;
    assert_eq!(last, (created[4..].to_vec(), None));
    let exact = list(&app, &mona, "?limit=5").await;
    assert_eq!(exact, (created, None));

    for (query, code) in [
        ("?status=used", "invalid_query"),
        ("?status=", "invalid_query"),
        ("?kind=Personal", "invalid_query"),
        ("?cursor=first", "invalid_cursor"),
        ("?limit=0", "invalid_limit"),
        ("?limit=101", "invalid_limit"),
    ] {
        app.read(&format!("{INVITATIONS}{query}"), Some(&mona))
            .await
            .expect_error(StatusCode::BAD_REQUEST, code);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn revokes_every_invitation_until_its_account_is_verified(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = manager(&app, "mona").await;
    let rita = manager(&app, "rita").await;
    let active = invite(&app, &mona).await;
    let expired = invite(&app, &mona).await;
    expire(&app, expired).await;
    let (pending, pending_account) =
        redeemed_invitation(&app, &mona, "pending", Some("1 day")).await;
    let (redeemed, _) = redeemed_invitation(&app, &mona, "verified", None).await;
    let (released, released_account) =
        redeemed_invitation(&app, &mona, "released", Some("-1 minute")).await;

    for id in [active, expired, released, pending] {
        let response = revoke(&app, &rita, id).await.expect(StatusCode::OK);
        let invitation = &response.body["invitation"];
        assert_eq!(invitation["status"], "revoked");
        assert!(invitation["revoked_at"].is_string());
        assert_eq!(
            invitation["revoked_by"],
            json!({ "id": rita.id(), "username": "rita" })
        );
        assert!(invitation["account"].is_null());
        assert_eq!(invitation, &show(&app, &mona, id).await);
        revoke(&app, &mona, id)
            .await
            .expect_error(StatusCode::CONFLICT, "invitation_revoked");
        assert_eq!(&show(&app, &mona, id).await, invitation);
    }
    let before = show(&app, &mona, redeemed).await;
    revoke(&app, &rita, redeemed)
        .await
        .expect_error(StatusCode::CONFLICT, "invitation_redeemed");
    assert_eq!(show(&app, &mona, redeemed).await, before);
    assert!(!is_admitted(&app, pending_account).await);
    assert!(!is_admitted(&app, released_account).await);
    assert_eq!(
        app.audit_entries(pending_account).await,
        [(
            "admission.withdrawn".to_owned(),
            Some(rita.id()),
            "identity".to_owned(),
            json!({ "admission_source": "invitation" }),
        )]
    );

    for id in ["first", &Uuid::now_v7().to_string()] {
        app.read(&format!("{INVITATIONS}/{id}"), Some(&mona))
            .await
            .expect_error(StatusCode::NOT_FOUND, "not_found");
        app.write(
            Method::POST,
            &format!("{INVITATIONS}/{id}/revoke"),
            &mona,
            Value::Null,
        )
        .await
        .expect_error(StatusCode::NOT_FOUND, "not_found");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn concurrent_revocations_succeed_once(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = manager(&app, "mona").await;
    let rita = manager(&app, "rita").await;
    let id = invite(&app, &mona).await;

    let (first, second) = tokio::join!(revoke(&app, &mona, id), revoke(&app, &rita, id));

    let (revoked, rejected) = if first.status == StatusCode::OK {
        (first, second)
    } else {
        (second, first)
    };
    let revoked = revoked.expect(StatusCode::OK);
    rejected.expect_error(StatusCode::CONFLICT, "invitation_revoked");
    assert_eq!(
        show(&app, &mona, id).await["revoked_by"],
        revoked.body["invitation"]["revoked_by"]
    );
    assert_eq!(app.audit_entries(id).await.len(), 2);
}

#[sqlx::test(migrations = "../migrations")]
async fn a_revocation_waits_for_a_running_redemption(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = manager(&app, "mona").await;
    let id = invite(&app, &mona).await;
    let account = insert_account(&app, "jane", Some("1 day")).await;

    let mut redemption = app.pool.begin().await.unwrap();
    sqlx::query(
        "UPDATE instance_invitations SET redeemed_at = now(), redeemed_by = $2 WHERE id = $1",
    )
    .bind(id)
    .bind(account)
    .execute(&mut *redemption)
    .await
    .unwrap();
    let revocation = tokio::spawn({
        let (app, mona) = (app.clone(), mona.clone());
        async move { revoke(&app, &mona, id).await }
    });
    app.wait_for_lock_waiters(1).await;
    redemption.commit().await.unwrap();

    revocation
        .await
        .unwrap()
        .expect_error(StatusCode::CONFLICT, "invitation_redeemed");
    let invitation = show(&app, &mona, id).await;
    assert_eq!(invitation["status"], "pending_verification");
    assert_eq!(invitation["account"]["username"], "jane");
}

#[sqlx::test(migrations = "../migrations")]
async fn audits_creations_and_revocations(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = manager(&app, "mona").await;
    let id = id_of(
        &create(
            &app,
            &mona,
            json!({ "email": ADDRESS, "note": NOTE, "expires_at": FAR_FUTURE }),
        )
        .await
        .expect(StatusCode::CREATED),
    );
    revoke(&app, &mona, id).await.expect(StatusCode::OK);
    revoke(&app, &mona, id).await.expect(StatusCode::CONFLICT);

    let entry = |action: &str, details: Value| {
        (
            action.to_owned(),
            Some(mona.id()),
            "invitation".to_owned(),
            details,
        )
    };
    assert_eq!(
        app.audit_entries(id).await,
        [
            entry(
                "invitation.created",
                json!({ "kind": "personal", "expires_at": FAR_FUTURE })
            ),
            entry("invitation.revoked", json!({})),
        ]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn the_command_line_acts_without_an_account(pool: PgPool) {
    let app = TestApp::new(pool);
    let parse = |expiry| NewInvitation::parse(None, expiry, Some(NOTE)).ok().unwrap();

    let created = create_invitation(
        &app.pool,
        APP_URL,
        None,
        parse(InvitationExpiry::AfterDays(14)),
    )
    .await
    .ok()
    .unwrap();
    let id = created.invitation.id;
    assert_eq!(
        created.link,
        format!("{APP_URL}/invite#code={}", created.code)
    );
    assert!(created.invitation.created_by.is_none());
    let is_two_weeks: bool = sqlx::query_scalar(
        "SELECT expires_at = created_at + interval '14 days'
         FROM instance_invitations WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert!(is_two_weeks);
    let past = InvitationExpiry::At("2020-01-31T12:00:00Z".to_owned());
    let rejected = create_invitation(&app.pool, APP_URL, None, parse(past)).await;
    assert!(matches!(
        rejected.err(),
        Some(InvitationError::ExpiryNotInFuture)
    ));

    let page = list_invitations(
        &app.pool,
        None,
        InvitationFilter::default(),
        PageRequest::largest(None),
    )
    .await
    .ok()
    .unwrap();
    assert_eq!(page.invitations.len(), 1);
    assert_eq!(page.invitations[0].id, id);
    let revoked = revoke_invitation(&app.pool, None, id).await.ok().unwrap();
    assert!(revoked.revoked_at.is_some());
    assert!(revoked.revoked_by.is_none());
    let repeated = revoke_invitation(&app.pool, None, id).await;
    assert!(matches!(repeated.err(), Some(InvitationError::Revoked)));

    let entry =
        |action: &str, details: Value| (action.to_owned(), None, "invitation".to_owned(), details);
    assert_eq!(
        app.audit_entries(id).await,
        [
            entry(
                "invitation.created",
                json!({
                    "kind": "transferable",
                    "expires_at": created.invitation.expires_at,
                    "source": "command_line"
                })
            ),
            entry("invitation.revoked", json!({ "source": "command_line" })),
        ]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_creations_per_account(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = manager(&app, "mona").await;
    let rita = manager(&app, "rita").await;
    create(&app, &mona, json!({ "note": "" }))
        .await
        .expect(StatusCode::BAD_REQUEST);
    for _ in 0..CREATIONS_PER_ACCOUNT {
        invite(&app, &mona).await;
    }

    let limited = create(&app, &mona, json!({}))
        .await
        .expect_error(StatusCode::TOO_MANY_REQUESTS, "rate_limited");

    let retry_after: u64 = limited.headers[RETRY_AFTER]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!((1..=600).contains(&retry_after));
    invite(&app, &rita).await;
    let (_, cursor) = list(&app, &mona, "?limit=60").await;
    assert!(cursor.is_some());
}

#[sqlx::test(migrations = "../migrations")]
async fn responses_are_never_stored(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = manager(&app, "mona").await;
    let created = create(&app, &mona, json!({}))
        .await
        .expect(StatusCode::CREATED);
    let id = id_of(&created);

    let page = app.read(INVITATIONS, Some(&mona)).await;
    let one = app.read(&invitation_path(id), Some(&mona)).await;
    let revoked = revoke(&app, &mona, id).await;

    for response in [created, page, one, revoked] {
        assert!(response.status.is_success());
        assert_eq!(response.headers[CACHE_CONTROL], "no-store");
    }
}
