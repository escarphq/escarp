// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

#[allow(dead_code)]
#[path = "common/moderation.rs"]
mod moderation;

use std::{net::SocketAddr, time::Duration};

use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{
        Method, Request, StatusCode,
        header::{CACHE_CONTROL, COOKIE, SET_COOKIE},
    },
};
use moderation::{ApiResponse, PASSWORD, Session, TestApp, document, licence, parse_id};
use rhemon_api::{
    accounts::clean_up_registrations,
    instance::{
        AdmissionError, InstanceAccess, SettingsChange, admit_account_by_username,
        admit_verified_accounts, awaits_admission, change_settings, withdraw_admission_by_username,
    },
    permissions::grant_administrator,
};
use serde_json::{Value, json};
use sqlx::{PgPool, Postgres, Transaction};
use tower::ServiceExt;
use uuid::Uuid;

const ADMISSIONS: &str = "/api/v1/instance/admissions";
const ROLE_CHANGES_LOCK_KEY: i64 = 0x6573_6361_7270_726f;
const RETENTION: Duration = Duration::from_secs(3600);
const MANY_ACCOUNTS: i32 = 1_203;
const SETTINGS: &str = "/api/v1/instance/settings";
const RACE_ROUNDS: usize = 6;

fn admission_path(identity: Uuid) -> String {
    format!("{ADMISSIONS}/{identity}")
}

async fn admitter(app: &TestApp, username: &str) -> Session {
    let session = app.sign_in(username).await;
    app.hold(&session, &["accounts.admit"]).await;
    session
}

async fn admit(app: &TestApp, actor: &Session, identity: Uuid) -> ApiResponse {
    app.write(Method::PUT, &admission_path(identity), actor, Value::Null)
        .await
}

async fn withdraw(app: &TestApp, actor: &Session, identity: Uuid) -> ApiResponse {
    app.write(
        Method::DELETE,
        &admission_path(identity),
        actor,
        Value::Null,
    )
    .await
}

async fn insert_identity(pool: &PgPool, kind: &str, username: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(kind)
        .bind(username)
        .execute(pool)
        .await
        .unwrap();
    id
}

async fn insert_user(pool: &PgPool, username: &str, verified: bool) -> Uuid {
    let id = insert_identity(pool, "user", username).await;
    sqlx::query(
        "INSERT INTO users (id, verification_deadline)
         VALUES ($1, CASE WHEN NOT $2 THEN now() + interval '1 hour' END)",
    )
    .bind(id)
    .bind(verified)
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn insert_invited_user(pool: &PgPool, username: &str, verified: bool) -> (Uuid, Uuid) {
    let user = insert_user(pool, username, verified).await;
    let invitation = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO instance_invitations (id, code_hash, kind, redeemed_at, redeemed_by)
         VALUES ($1, sha256($1::text::bytea), 'transferable', now(), $2)",
    )
    .bind(invitation)
    .bind(user)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO instance_admissions (identity_id, source, invitation_id)
         VALUES ($1, 'invitation', $2)",
    )
    .bind(user)
    .bind(invitation)
    .execute(pool)
    .await
    .unwrap();
    (user, invitation)
}

async fn set_access(pool: &PgPool, access: &str) {
    sqlx::query("UPDATE instance_settings SET access = $1")
        .bind(access)
        .execute(pool)
        .await
        .unwrap();
}

async fn is_admitted(pool: &PgPool, identity: Uuid) -> bool {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM instance_admissions WHERE identity_id = $1)")
        .bind(identity)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn session_is_admitted(app: &TestApp, session: &Session) -> Value {
    app.read("/api/v1/auth/session", Some(session))
        .await
        .expect(StatusCode::OK)
        .body["admitted"]
        .clone()
}

async fn restrict(pool: &PgPool, target: Uuid) {
    sqlx::query(
        "INSERT INTO account_restrictions (id, identity_id, reason, created_by)
         VALUES (gen_random_uuid(), $1, 'Repeated vandalism', gen_random_uuid())",
    )
    .bind(target)
    .execute(pool)
    .await
    .unwrap();
}

async fn lock_role_changes(pool: &PgPool) -> Transaction<'static, Postgres> {
    let mut transaction = pool.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(ROLE_CHANGES_LOCK_KEY)
        .execute(&mut *transaction)
        .await
        .unwrap();
    transaction
}

async fn count_admitted_administrators(pool: &PgPool) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM instance_admissions
         JOIN role_assignments
           ON role_assignments.identity_id = instance_admissions.identity_id
         JOIN roles ON roles.id = role_assignments.role_id AND roles.name = 'Administrator'
         WHERE NOT EXISTS (
             SELECT 1 FROM account_restrictions
             WHERE account_restrictions.identity_id = instance_admissions.identity_id
               AND account_restrictions.ended_at IS NULL
         )",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn current_access(pool: &PgPool) -> String {
    sqlx::query_scalar("SELECT access FROM instance_settings")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn administrator(app: &TestApp, username: &str) -> Session {
    let session = app.sign_in(username).await;
    grant_administrator(&app.pool, username).await.unwrap();
    session
}

fn audit_entry(
    action: &str,
    actor: Option<&Session>,
    source: &str,
) -> (String, Option<Uuid>, String, Value) {
    (
        action.to_owned(),
        actor.map(Session::id),
        "identity".to_owned(),
        match actor {
            Some(_) => json!({ "admission_source": source }),
            None => json!({ "admission_source": source, "source": "command_line" }),
        },
    )
}

#[sqlx::test(migrations = "../migrations")]
async fn grants_and_withdraws_an_admission(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = admitter(&app, "mona").await;
    let jane = app.sign_in("jane").await;
    assert_eq!(session_is_admitted(&app, &jane).await, false);
    let missing = app
        .read(&admission_path(jane.id()), Some(&mona))
        .await
        .expect(StatusCode::OK);
    assert_eq!(missing.headers[CACHE_CONTROL], "no-store");
    assert_eq!(missing.body, json!({ "admission": null }));

    let granted = admit(&app, &mona, jane.id())
        .await
        .expect(StatusCode::CREATED);
    assert_eq!(granted.headers[CACHE_CONTROL], "no-store");
    let granted_at = granted.body["admission"]["granted_at"].clone();
    assert!(granted_at.as_str().unwrap().ends_with('Z'));
    assert_eq!(
        granted.body,
        json!({ "admission": {
            "account": { "id": jane.id(), "username": "jane" },
            "source": "administrator",
            "invitation_id": null,
            "granted_by": { "id": mona.id(), "username": "mona" },
            "granted_at": granted_at
        }})
    );
    assert_eq!(session_is_admitted(&app, &jane).await, true);

    let repeated = admit(&app, &mona, jane.id()).await.expect(StatusCode::OK);
    assert_eq!(repeated.body, granted.body);
    let shown = app
        .read(&admission_path(jane.id()), Some(&mona))
        .await
        .expect(StatusCode::OK);
    assert_eq!(shown.body, granted.body);

    withdraw(&app, &mona, jane.id())
        .await
        .expect(StatusCode::NO_CONTENT);
    assert_eq!(session_is_admitted(&app, &jane).await, false);
    withdraw(&app, &mona, jane.id())
        .await
        .expect_error(StatusCode::NOT_FOUND, "not_found");

    assert_eq!(
        app.audit_entries(jane.id()).await,
        [
            audit_entry("admission.granted", Some(&mona), "administrator"),
            audit_entry("admission.withdrawn", Some(&mona), "administrator"),
        ]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn reports_the_admission_in_every_access_mode(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut jane = app.sign_in("jane").await;
    for admitted in [false, true] {
        if admitted {
            admit_account_by_username(&app.pool, "jane").await.unwrap();
        }
        for access in ["public", "private"] {
            set_access(&app.pool, access).await;
            let login = app
                .write(
                    Method::POST,
                    "/api/v1/auth/login",
                    &jane,
                    json!({ "identifier": "jane", "password": PASSWORD }),
                )
                .await
                .expect(StatusCode::OK);
            assert_eq!(login.body["admitted"], admitted, "{access}");
            let cookie = login.headers[SET_COOKIE].to_str().unwrap();
            jane.cookie = cookie.split(';').next().unwrap().to_owned();
            assert_eq!(session_is_admitted(&app, &jane).await, admitted, "{access}");
        }
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_the_permission_to_admit(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let other_permissions = [
        "accounts.restrict",
        "instance.configure",
        "invitations.manage",
        "roles.assign",
    ];
    app.hold(&jane, &other_permissions).await;
    let (admitted, _) = insert_invited_user(&app.pool, "admitted", true).await;
    let waiting = insert_user(&app.pool, "waiting", true).await;

    for path in [ADMISSIONS.to_owned(), admission_path(admitted)] {
        app.read(&path, Some(&jane))
            .await
            .expect_error(StatusCode::FORBIDDEN, "permission_denied");
        app.read(&path, None)
            .await
            .expect_error(StatusCode::UNAUTHORIZED, "unauthenticated");
    }
    for identity in [waiting, jane.id()] {
        admit(&app, &jane, identity)
            .await
            .expect_error(StatusCode::FORBIDDEN, "permission_denied");
    }
    withdraw(&app, &jane, admitted)
        .await
        .expect_error(StatusCode::FORBIDDEN, "permission_denied");

    app.hold(&jane, &["accounts.admit"]).await;
    for (method, identity) in [(Method::PUT, waiting), (Method::DELETE, admitted)] {
        let mut request = Request::builder()
            .method(method)
            .uri(admission_path(identity))
            .header(COOKIE, &jane.cookie)
            .body(Body::empty())
            .unwrap();
        let peer: SocketAddr = "198.51.100.7:50000".parse().unwrap();
        request.extensions_mut().insert(ConnectInfo(peer));
        let response = app.router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
    restrict(&app.pool, jane.id()).await;
    admit(&app, &jane, waiting)
        .await
        .expect_error(StatusCode::FORBIDDEN, "account_restricted");
    withdraw(&app, &jane, admitted)
        .await
        .expect_error(StatusCode::FORBIDDEN, "account_restricted");
    assert!(is_admitted(&app.pool, admitted).await);
    assert!(!is_admitted(&app.pool, waiting).await);
}

#[sqlx::test(migrations = "../migrations")]
async fn admits_only_verified_accounts_of_people(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = admitter(&app, "mona").await;
    let unverified = insert_user(&app.pool, "unverified", false).await;
    let (invited, _) = insert_invited_user(&app.pool, "invited", false).await;
    let bot = insert_identity(&app.pool, "bot", "archive_bot").await;

    for identity in [unverified, invited, bot] {
        admit(&app, &mona, identity)
            .await
            .expect_error(StatusCode::CONFLICT, "account_not_eligible");
    }
    let shown = app
        .read(&admission_path(bot), Some(&mona))
        .await
        .expect(StatusCode::OK);
    assert_eq!(shown.body, json!({ "admission": null }));
    withdraw(&app, &mona, bot)
        .await
        .expect_error(StatusCode::NOT_FOUND, "not_found");
    withdraw(&app, &mona, invited)
        .await
        .expect(StatusCode::NO_CONTENT);
    assert_eq!(
        app.audit_entries(invited).await,
        [audit_entry(
            "admission.withdrawn",
            Some(&mona),
            "invitation"
        )]
    );

    for path in [
        admission_path(Uuid::now_v7()),
        format!("{ADMISSIONS}/not-an-id"),
    ] {
        app.read(&path, Some(&mona))
            .await
            .expect_error(StatusCode::NOT_FOUND, "not_found");
        for method in [Method::PUT, Method::DELETE] {
            app.write(method, &path, &mona, Value::Null)
                .await
                .expect_error(StatusCode::NOT_FOUND, "not_found");
        }
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_admissions_and_restrictions_apart(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["accounts.admit", "accounts.restrict"])
        .await;
    let jane = app.sign_in("jane").await;
    let restrictions = format!("/api/v1/identities/{}/restrictions", jane.id());
    let notice = json!({ "reason": "Repeated vandalism" });
    let article = json!({
        "slug": "subject",
        "language": "en",
        "document": document("article", "Subject"),
        "licence": licence()
    });

    let restricted = app
        .write(Method::POST, &restrictions, &mona, notice.clone())
        .await
        .expect(StatusCode::CREATED);
    admit(&app, &mona, jane.id())
        .await
        .expect(StatusCode::CREATED);
    app.write(Method::POST, "/api/v1/articles", &jane, article.clone())
        .await
        .expect_error(StatusCode::FORBIDDEN, "account_restricted");

    let restriction = parse_id(&restricted.body["restriction"]["id"]);
    let lift = format!("/api/v1/restrictions/{restriction}/lift");
    app.write(Method::POST, &lift, &mona, json!({}))
        .await
        .expect(StatusCode::OK);
    app.write(Method::POST, &restrictions, &mona, notice)
        .await
        .expect(StatusCode::CREATED);
    assert_eq!(session_is_admitted(&app, &jane).await, true);

    withdraw(&app, &mona, jane.id())
        .await
        .expect(StatusCode::NO_CONTENT);
    app.write(Method::POST, "/api/v1/articles", &jane, article)
        .await
        .expect_error(StatusCode::FORBIDDEN, "account_restricted");
}

#[sqlx::test(migrations = "../migrations")]
async fn grants_no_permissions(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = admitter(&app, "mona").await;
    let jane = app.sign_in("jane").await;
    admit(&app, &mona, jane.id())
        .await
        .expect(StatusCode::CREATED);

    let own = app
        .read("/api/v1/account/permissions", Some(&jane))
        .await
        .expect(StatusCode::OK);
    assert_eq!(own.body["permissions"], json!([]));
    assert_eq!(own.body["roles"], json!([]));
    app.read(ADMISSIONS, Some(&jane))
        .await
        .expect_error(StatusCode::FORBIDDEN, "permission_denied");
}

#[sqlx::test(migrations = "../migrations")]
async fn protects_own_and_more_privileged_admissions(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = admitter(&app, "mona").await;
    let peer = admitter(&app, "peer").await;
    let owner = insert_user(&app.pool, "owner", true).await;
    grant_administrator(&app.pool, "owner").await.unwrap();
    for account in [mona.id(), peer.id(), owner] {
        admit(&app, &mona, account)
            .await
            .expect(StatusCode::CREATED);
    }

    withdraw(&app, &mona, mona.id())
        .await
        .expect_error(StatusCode::CONFLICT, "cannot_withdraw_own_admission");
    withdraw(&app, &mona, owner)
        .await
        .expect_error(StatusCode::FORBIDDEN, "permission_denied");
    restrict(&app.pool, owner).await;
    withdraw(&app, &mona, owner)
        .await
        .expect_error(StatusCode::FORBIDDEN, "permission_denied");
    assert!(is_admitted(&app.pool, mona.id()).await);
    assert!(is_admitted(&app.pool, owner).await);

    withdraw(&app, &mona, peer.id())
        .await
        .expect(StatusCode::NO_CONTENT);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_an_admitted_administrator_on_a_private_instance(pool: PgPool) {
    let first = insert_user(&pool, "first", true).await;
    let second = insert_user(&pool, "second", true).await;
    for username in ["first", "second"] {
        grant_administrator(&pool, username).await.unwrap();
    }
    admit_account_by_username(&pool, "first").await.unwrap();
    withdraw_admission_by_username(&pool, "first")
        .await
        .unwrap();

    admit_account_by_username(&pool, "first").await.unwrap();
    set_access(&pool, "private").await;
    let refused = withdraw_admission_by_username(&pool, "first").await;
    assert!(
        matches!(&refused, Err(AdmissionError::Authority(error))
            if error.to_string().contains("no unrestricted account")),
        "{refused:?}"
    );
    assert!(refused.unwrap_err().leaves_no_administrator());
    assert!(is_admitted(&pool, first).await);

    admit_account_by_username(&pool, "second").await.unwrap();
    withdraw_admission_by_username(&pool, "first")
        .await
        .unwrap();
    assert!(!is_admitted(&pool, first).await);
    assert!(is_admitted(&pool, second).await);
}

#[sqlx::test(migrations = "../migrations")]
async fn refuses_changes_once_the_admission_of_the_actor_is_withdrawn(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = admitter(&app, "mona").await;
    admit(&app, &mona, mona.id())
        .await
        .expect(StatusCode::CREATED);
    let (other, _) = insert_invited_user(&app.pool, "other", true).await;
    set_access(&app.pool, "private").await;

    let mut lock = lock_role_changes(&app.pool).await;
    let requests = [(Method::PUT, mona.id()), (Method::DELETE, other)].map(|(method, target)| {
        let (app, mona) = (app.clone(), mona.clone());
        tokio::spawn(async move {
            app.write(method, &admission_path(target), &mona, Value::Null)
                .await
        })
    });
    app.wait_for_lock_waiters(2).await;
    sqlx::query("DELETE FROM instance_admissions WHERE identity_id = $1")
        .bind(mona.user_id)
        .execute(&mut *lock)
        .await
        .unwrap();
    lock.commit().await.unwrap();

    for request in requests {
        request
            .await
            .unwrap()
            .expect_error(StatusCode::FORBIDDEN, "instance_access_required");
    }
    assert!(!is_admitted(&app.pool, mona.id()).await);
    assert!(is_admitted(&app.pool, other).await);
}

#[sqlx::test(migrations = "../migrations")]
async fn mutual_withdrawals_keep_an_admitted_administrator(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = administrator(&app, "alice").await;
    let bob = administrator(&app, "bob").await;
    set_access(&app.pool, "private").await;

    for round in 0..RACE_ROUNDS {
        for username in ["alice", "bob"] {
            admit_account_by_username(&app.pool, username)
                .await
                .unwrap();
        }
        let withdrawals = [(&alice, &bob), (&bob, &alice)].map(|(actor, target)| {
            let (app, actor, target) = (app.clone(), actor.clone(), target.id());
            tokio::spawn(async move { withdraw(&app, &actor, target).await })
        });
        let mut responses = Vec::new();
        for withdrawal in withdrawals {
            responses.push(withdrawal.await.unwrap());
        }

        let (withdrawn, refused): (Vec<_>, Vec<_>) = responses
            .into_iter()
            .partition(|response| response.status == StatusCode::NO_CONTENT);
        assert_eq!(withdrawn.len(), 1, "round {round}");
        for response in refused {
            response.expect_error(StatusCode::FORBIDDEN, "instance_access_required");
        }
        assert_eq!(count_admitted_administrators(&app.pool).await, 1);
        assert_ne!(
            is_admitted(&app.pool, alice.id()).await,
            is_admitted(&app.pool, bob.id()).await
        );
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn closing_while_withdrawing_the_last_admitted_administrator_keeps_one(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = administrator(&app, "alice").await;
    let bob = administrator(&app, "bob").await;
    let close = json!({ "access": "private" });

    for round in 0..RACE_ROUNDS {
        set_access(&app.pool, "public").await;
        admit_account_by_username(&app.pool, "alice").await.unwrap();
        let closing = tokio::spawn({
            let (app, alice, close) = (app.clone(), alice.clone(), close.clone());
            async move { app.write(Method::PATCH, SETTINGS, &alice, close).await }
        });
        let withdrawal = tokio::spawn({
            let (app, bob, alice) = (app.clone(), bob.clone(), alice.id());
            async move { withdraw(&app, &bob, alice).await }
        });
        let (closing, withdrawal) = (closing.await.unwrap(), withdrawal.await.unwrap());

        if closing.status == StatusCode::OK {
            withdrawal.expect_error(StatusCode::FORBIDDEN, "instance_access_required");
            assert_eq!(current_access(&app.pool).await, "private");
            assert!(is_admitted(&app.pool, alice.id()).await);
        } else {
            closing.expect_error(StatusCode::CONFLICT, "own_admission_missing");
            withdrawal.expect(StatusCode::NO_CONTENT);
            assert_eq!(current_access(&app.pool).await, "public", "round {round}");
            assert!(!is_admitted(&app.pool, alice.id()).await);
        }
    }

    let close = SettingsChange {
        access: Some(InstanceAccess::Private),
        registration: None,
    };
    for round in 0..RACE_ROUNDS {
        set_access(&app.pool, "public").await;
        admit_account_by_username(&app.pool, "alice").await.unwrap();

        let (closing, withdrawal) = tokio::join!(
            change_settings(&app.pool, None, close),
            withdraw_admission_by_username(&app.pool, "alice"),
        );

        match (closing, withdrawal) {
            (Ok(settings), Err(refused)) => {
                assert_eq!(settings.access, InstanceAccess::Private);
                assert!(refused.leaves_no_administrator(), "{refused}");
                assert_eq!(count_admitted_administrators(&app.pool).await, 1);
            }
            (Err(refused), Ok(())) => {
                assert!(refused.leaves_no_administrator(), "{refused}");
                assert_eq!(current_access(&app.pool).await, "public", "round {round}");
            }
            outcome => panic!("unexpected outcome {outcome:?}"),
        }
    }
}

fn usernames(page: &ApiResponse) -> Vec<&str> {
    page.body["admissions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|admission| admission["account"]["username"].as_str().unwrap())
        .collect()
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_admissions_with_filters_and_pages(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = admitter(&app, "mona").await;
    let (_, invitation) = insert_invited_user(&app.pool, "ann_invited", true).await;
    for username in ["ann.1", "ann.2", "ann.3"] {
        insert_user(&app.pool, username, true).await;
    }
    assert_eq!(admit_verified_accounts(&app.pool).await.unwrap(), 4);
    let granted = insert_user(&app.pool, "annx1", true).await;
    admit(&app, &mona, granted)
        .await
        .expect(StatusCode::CREATED);

    let all = app
        .read(ADMISSIONS, Some(&mona))
        .await
        .expect(StatusCode::OK);
    assert_eq!(all.headers[CACHE_CONTROL], "no-store");
    assert_eq!(
        usernames(&all),
        ["annx1", "ann.3", "ann.2", "ann.1", "mona", "ann_invited"]
    );
    assert_eq!(all.body["next_cursor"], Value::Null);
    let admissions = &all.body["admissions"];
    for (index, source, invitation_id) in [
        (1, "command_line", Value::Null),
        (5, "invitation", json!(invitation)),
    ] {
        assert_eq!(admissions[index]["source"], source);
        assert_eq!(admissions[index]["invitation_id"], invitation_id);
        assert_eq!(admissions[index]["granted_by"], Value::Null);
    }

    let mut collected = Vec::new();
    let mut path = format!("{ADMISSIONS}?limit=2");
    loop {
        let page = app.read(&path, Some(&mona)).await.expect(StatusCode::OK);
        assert_eq!(usernames(&page).len(), 2);
        collected.extend(usernames(&page).into_iter().map(str::to_owned));
        let Some(cursor) = page.body["next_cursor"].as_str() else {
            break;
        };
        path = format!("{ADMISSIONS}?limit=2&cursor={cursor}");
    }
    assert_eq!(collected, usernames(&all));

    let bulk = vec!["ann.3", "ann.2", "ann.1"];
    for (query, expected) in [
        ("username=ANN.", bulk.clone()),
        ("username=ann_", vec!["ann_invited"]),
        ("username=nobody", vec![]),
        ("source=administrator", vec!["annx1"]),
        ("source=invitation", vec!["ann_invited"]),
        ("source=command_line&username=ann", bulk),
    ] {
        let page = app
            .read(&format!("{ADMISSIONS}?{query}"), Some(&mona))
            .await
            .expect(StatusCode::OK);
        assert_eq!(usernames(&page), expected, "{query}");
    }
    for (query, code) in [
        ("username=", "invalid_query"),
        ("username=a%25", "invalid_query"),
        ("source=nobody", "invalid_query"),
        ("source=invitation&source=invitation", "invalid_query"),
        ("cursor=1", "invalid_cursor"),
        ("limit=0", "invalid_limit"),
        ("limit=101", "invalid_limit"),
    ] {
        app.read(&format!("{ADMISSIONS}?{query}"), Some(&mona))
            .await
            .expect_error(StatusCode::BAD_REQUEST, code);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn cleanup_removes_expired_admitted_registrations(pool: PgPool) {
    let (expired, invitation) = insert_invited_user(&pool, "expired", false).await;
    let (verified, _) = insert_invited_user(&pool, "verified", true).await;
    sqlx::query(
        "UPDATE users SET verification_deadline = now() - interval '1 second' WHERE id = $1",
    )
    .bind(expired)
    .execute(&pool)
    .await
    .unwrap();

    let cleanup = clean_up_registrations(&pool, RETENTION).await.unwrap();

    assert_eq!(cleanup.registrations, 1);
    assert!(!is_admitted(&pool, expired).await);
    assert!(is_admitted(&pool, verified).await);
    let redeemed_by: Option<Uuid> =
        sqlx::query_scalar("SELECT redeemed_by FROM instance_invitations WHERE id = $1")
            .bind(invitation)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(redeemed_by, None);
}

#[sqlx::test(migrations = "../migrations")]
async fn serializes_concurrent_changes_of_one_admission(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = admitter(&app, "mona").await;
    let jane = insert_user(&app.pool, "jane", true).await;
    let send = |method: Method| {
        let (app, mona) = (app.clone(), mona.clone());
        tokio::spawn(async move {
            app.write(method, &admission_path(jane), &mona, Value::Null)
                .await
                .status
        })
    };

    let lock = lock_role_changes(&app.pool).await;
    let grants = [send(Method::PUT), send(Method::PUT)];
    app.wait_for_lock_waiters(2).await;
    lock.commit().await.unwrap();
    let mut statuses = Vec::new();
    for grant in grants {
        statuses.push(grant.await.unwrap());
    }
    statuses.sort_unstable();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::CREATED]);

    let lock = lock_role_changes(&app.pool).await;
    let (grant, withdrawal) = (send(Method::PUT), send(Method::DELETE));
    app.wait_for_lock_waiters(2).await;
    lock.commit().await.unwrap();
    assert_eq!(withdrawal.await.unwrap(), StatusCode::NO_CONTENT);
    let granted_again = match grant.await.unwrap() {
        StatusCode::CREATED => true,
        StatusCode::OK => false,
        status => panic!("unexpected status {status}"),
    };

    assert_eq!(is_admitted(&app.pool, jane).await, granted_again);
    let entries = app.audit_entries(jane).await;
    let actions: Vec<&str> = entries.iter().map(|entry| entry.0.as_str()).collect();
    let mut expected = vec!["admission.granted", "admission.withdrawn"];
    if granted_again {
        expected.push("admission.granted");
    }
    assert_eq!(actions, expected);
}

#[sqlx::test(migrations = "../migrations")]
async fn admits_and_withdraws_from_the_command_line(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let jane = insert_user(&pool, "jane", true).await;
    insert_user(&pool, "unverified", false).await;
    insert_identity(&pool, "bot", "archive_bot").await;
    let (invited, _) = insert_invited_user(&pool, "invited", false).await;

    assert!(admit_account_by_username(&pool, "Jane").await.unwrap());
    assert!(!admit_account_by_username(&pool, "jane").await.unwrap());
    for username in ["unverified", "archive_bot"] {
        let refused = admit_account_by_username(&pool, username).await;
        assert!(matches!(refused, Err(AdmissionError::AccountNotEligible)));
        let refused = withdraw_admission_by_username(&pool, username).await;
        assert!(matches!(refused, Err(AdmissionError::NotAdmitted)));
    }
    for username in ["nobody", "not a name"] {
        let refused = admit_account_by_username(&pool, username).await;
        assert!(matches!(refused, Err(AdmissionError::UnknownAccount)));
        let refused = withdraw_admission_by_username(&pool, username).await;
        assert!(matches!(refused, Err(AdmissionError::UnknownAccount)));
    }
    for username in ["jane", "invited"] {
        withdraw_admission_by_username(&pool, username)
            .await
            .unwrap();
    }

    assert!(!is_admitted(&pool, jane).await);
    assert!(!is_admitted(&pool, invited).await);
    assert_eq!(
        app.audit_entries(jane).await,
        [
            audit_entry("admission.granted", None, "command_line"),
            audit_entry("admission.withdrawn", None, "command_line"),
        ]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn tells_whether_an_account_awaits_admission(pool: PgPool) {
    insert_user(&pool, "jane", true).await;
    insert_user(&pool, "admitted", true).await;
    admit_account_by_username(&pool, "admitted").await.unwrap();

    assert!(!awaits_admission(&pool, "jane").await.unwrap());
    set_access(&pool, "private").await;
    assert!(awaits_admission(&pool, "Jane").await.unwrap());
    for username in ["admitted", "nobody", "not a name"] {
        assert!(
            !awaits_admission(&pool, username).await.unwrap(),
            "{username}"
        );
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn admits_every_verified_account_from_the_command_line(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    sqlx::query(
        "WITH accounts AS (
             INSERT INTO identities (id, kind, username)
             SELECT gen_random_uuid(), 'user', 'user_' || number
             FROM generate_series(1, $1) AS number
             RETURNING id
         )
         INSERT INTO users (id) SELECT id FROM accounts",
    )
    .bind(MANY_ACCOUNTS)
    .execute(&pool)
    .await
    .unwrap();
    let restricted = insert_user(&pool, "restricted", true).await;
    restrict(&pool, restricted).await;
    let unverified = insert_user(&pool, "unverified", false).await;
    let bot = insert_identity(&pool, "bot", "archive_bot").await;
    let (invited, _) = insert_invited_user(&pool, "invited", true).await;

    let admitted = admit_verified_accounts(&pool).await.unwrap();
    assert_eq!(admitted, u64::try_from(MANY_ACCOUNTS).unwrap() + 1);
    assert_eq!(admit_verified_accounts(&pool).await.unwrap(), 0);

    assert!(is_admitted(&pool, restricted).await);
    assert!(!is_admitted(&pool, unverified).await);
    assert!(!is_admitted(&pool, bot).await);
    assert!(app.audit_entries(invited).await.is_empty());
    assert_eq!(
        app.audit_entries(restricted).await,
        [audit_entry("admission.granted", None, "command_line")]
    );
    let (entries, targets): (i64, i64) =
        sqlx::query_as("SELECT count(*), count(DISTINCT target_id) FROM audit_log_entries")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(entries, i64::from(MANY_ACCOUNTS) + 1);
    assert_eq!(targets, entries);
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_verified_accounts_that_wait_for_admission(pool: PgPool) {
    let app = TestApp::new(pool);
    let ada = admitter(&app, "ada").await;
    insert_user(&app.pool, "pending", false).await;
    insert_invited_user(&app.pool, "invited", true).await;
    insert_identity(&app.pool, "bot", "helperbot").await;
    let waiting = insert_user(&app.pool, "waiting", true).await;
    sqlx::query(
        "INSERT INTO user_emails (id, user_id, address, normalized_address, verified_at)
         VALUES (gen_random_uuid(), $1, 'waiting@example.org', 'waiting@example.org', now())",
    )
    .bind(waiting)
    .execute(&app.pool)
    .await
    .unwrap();

    let listed = app
        .read(&format!("{ADMISSIONS}/pending"), Some(&ada))
        .await
        .expect(StatusCode::OK);
    assert!(
        listed.headers[CACHE_CONTROL]
            .to_str()
            .unwrap()
            .contains("no-store")
    );
    let usernames: Vec<&str> = listed.body["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|account| account["username"].as_str().unwrap())
        .collect();
    assert_eq!(usernames, ["waiting", "ada"]);
    let first = &listed.body["accounts"][0];
    assert_eq!(first["id"], json!(waiting));
    assert_eq!(first["display_name"], "waiting");
    assert!(first["registered_at"].is_string());
    assert!(first["verified_at"].is_string());
    assert_eq!(first["restricted"], Value::Null);
    assert!(first.get("email").is_none());

    let page = app
        .read(&format!("{ADMISSIONS}/pending?limit=1"), Some(&ada))
        .await
        .expect(StatusCode::OK);
    assert_eq!(page.body["accounts"][0]["username"], "waiting");
    let cursor = page.body["next_cursor"].as_str().unwrap();
    let next = app
        .read(
            &format!("{ADMISSIONS}/pending?limit=1&cursor={cursor}"),
            Some(&ada),
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(next.body["accounts"][0]["username"], "ada");
    assert_eq!(next.body["next_cursor"], Value::Null);
    let filtered = app
        .read(&format!("{ADMISSIONS}/pending?username=WAIT"), Some(&ada))
        .await
        .expect(StatusCode::OK);
    assert_eq!(filtered.body["accounts"].as_array().unwrap().len(), 1);
    for query in ["username=a%25", "cursor=nope", "limit=0"] {
        app.read(&format!("{ADMISSIONS}/pending?{query}"), Some(&ada))
            .await
            .expect(StatusCode::BAD_REQUEST);
    }

    restrict(&app.pool, waiting).await;
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["accounts.admit", "accounts.restrict"])
        .await;
    let restricted = app
        .read(
            &format!("{ADMISSIONS}/pending?username=waiting"),
            Some(&mona),
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(restricted.body["accounts"][0]["restricted"], true);
    let unrestricted = app
        .read(&format!("{ADMISSIONS}/pending?username=ada"), Some(&mona))
        .await
        .expect(StatusCode::OK);
    assert_eq!(unrestricted.body["accounts"][0]["restricted"], false);

    admit(&app, &ada, waiting).await.expect(StatusCode::CREATED);
    let after = app
        .read(&format!("{ADMISSIONS}/pending"), Some(&ada))
        .await
        .expect(StatusCode::OK);
    assert!(
        after.body["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .all(|account| account["username"] != "waiting")
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn summarizes_admitted_and_waiting_accounts(pool: PgPool) {
    let app = TestApp::new(pool);
    let ada = admitter(&app, "ada").await;
    insert_user(&app.pool, "pending", false).await;
    insert_invited_user(&app.pool, "unconfirmed", false).await;
    insert_invited_user(&app.pool, "invited", true).await;
    insert_identity(&app.pool, "bot", "helperbot").await;
    let waiting = insert_user(&app.pool, "waiting", true).await;
    let summary = format!("{ADMISSIONS}/summary");

    let before = app.read(&summary, Some(&ada)).await.expect(StatusCode::OK);
    assert_eq!(before.body, json!({ "admitted": 1, "waiting": 2 }));
    admit(&app, &ada, waiting).await.expect(StatusCode::CREATED);
    let after = app.read(&summary, Some(&ada)).await.expect(StatusCode::OK);
    assert_eq!(after.body, json!({ "admitted": 2, "waiting": 1 }));

    let jane = app.sign_in("jane").await;
    for path in [summary.clone(), format!("{ADMISSIONS}/pending")] {
        app.read(&path, Some(&jane))
            .await
            .expect_error(StatusCode::FORBIDDEN, "permission_denied");
        app.read(&path, None).await.expect(StatusCode::UNAUTHORIZED);
    }
}
