// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

#[allow(dead_code)]
#[path = "common/moderation.rs"]
mod moderation;

use std::{convert::Infallible, net::SocketAddr, time::Duration};

use axum::{
    body::{Body, Bytes},
    extract::ConnectInfo,
    http::{
        Method, Request, StatusCode,
        header::{CACHE_CONTROL, CONTENT_LENGTH, CONTENT_TYPE, COOKIE},
    },
};
use futures_util::stream;
use moderation::{
    ARTICLE_CHANGES, ApiResponse, Change, PASSWORD, Session, TestApp, document, licence, parse_id,
};
use rhemon_api::permissions::{GrantAdministratorError, grant_administrator};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const CONTRIBUTIONS_LOCK_NAMESPACE: i32 = 0x7265_7374;
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(10);
const REASON: &str = "Repeated vandalism";
const NOTE: &str = "See the secret case file";
const FAR_FUTURE: &str = "2199-01-31T12:00:00Z";
const OWN_RESTRICTION: &str = "/api/v1/account/restriction";
const PROFILE_DOCUMENT: &str = "/api/v1/account/profile/document";
const PROFILE_VISIBILITY: &str = "/api/v1/account/profile/document/visibility";

fn restrictions_of(session: &Session) -> String {
    restrictions_path(session.id())
}

fn restrictions_path(identity: Uuid) -> String {
    format!("/api/v1/identities/{identity}/restrictions")
}

fn notice(expires_at: Option<&str>) -> Value {
    json!({ "reason": REASON, "internal_note": NOTE, "expires_at": expires_at })
}

async fn administrator(app: &TestApp, username: &str) -> Session {
    let session = app.sign_in(username).await;
    grant_administrator(&app.pool, username).await.unwrap();
    session
}

async fn restrict(app: &TestApp, actor: &Session, target: &Session) -> ApiResponse {
    app.write(
        Method::POST,
        &restrictions_of(target),
        actor,
        notice(Some(FAR_FUTURE)),
    )
    .await
}

async fn lift(app: &TestApp, actor: &Session, restriction: Uuid) -> ApiResponse {
    app.write(
        Method::POST,
        &format!("/api/v1/restrictions/{restriction}/lift"),
        actor,
        json!({ "internal_note": "Appeal accepted" }),
    )
    .await
}

fn restriction_id(response: &ApiResponse) -> Uuid {
    parse_id(&response.body["restriction"]["id"])
}

async fn insert_restriction(app: &TestApp, target: &Session, expired: bool) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO account_restrictions
             (id, identity_id, reason, internal_note, created_by, created_at, expires_at)
         VALUES ($1, $2, 'Repeated vandalism', 'Note', gen_random_uuid(),
                 now() - interval '2 hours',
                 CASE WHEN $3 THEN now() - interval '1 hour' END)",
    )
    .bind(id)
    .bind(target.user_id)
    .bind(expired)
    .execute(&app.pool)
    .await
    .unwrap();
    id
}

async fn end_restriction(app: &TestApp, id: Uuid) {
    sqlx::query(
        "UPDATE account_restrictions
         SET ended_at = clock_timestamp(), ended_by = gen_random_uuid()
         WHERE id = $1",
    )
    .bind(id)
    .execute(&app.pool)
    .await
    .unwrap();
}

fn contributions_lock_key(session: &Session) -> i32 {
    let (high, low) = session.id().as_u64_pair();
    let folded = high ^ low;
    (folded ^ (folded >> 32)) as i32
}

async fn permissions_of(app: &TestApp, session: &Session) -> Value {
    app.read("/api/v1/account/permissions", Some(session))
        .await
        .expect(StatusCode::OK)
        .body["permissions"]
        .clone()
}

#[sqlx::test(migrations = "../migrations")]
async fn restricts_an_account_and_lifts_the_restriction(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["accounts.restrict"]).await;
    let jane = app.sign_in("jane").await;

    let created = restrict(&app, &mona, &jane)
        .await
        .expect(StatusCode::CREATED);
    assert_eq!(created.headers[CACHE_CONTROL], "no-store");
    let id = restriction_id(&created);
    let restriction = &created.body["restriction"];
    assert_eq!(
        restriction["identity"],
        json!({ "id": jane.id(), "username": "jane" })
    );
    assert_eq!(
        restriction["created_by"],
        json!({ "id": mona.id(), "username": "mona" })
    );
    assert_eq!(restriction["reason"], REASON);
    assert_eq!(restriction["internal_note"], NOTE);
    assert_eq!(restriction["expires_at"], FAR_FUTURE);
    assert_eq!(restriction["state"], "active");
    for field in ["ended_at", "ended_by", "end_note"] {
        assert!(restriction[field].is_null(), "{field}");
    }

    let own = app
        .read(OWN_RESTRICTION, Some(&jane))
        .await
        .expect(StatusCode::OK);
    assert_eq!(own.headers[CACHE_CONTROL], "no-store");
    assert_eq!(
        own.body,
        json!({ "restriction": {
            "id": id,
            "reason": REASON,
            "created_at": restriction["created_at"],
            "expires_at": FAR_FUTURE
        }})
    );
    let rejected = app
        .write(
            Method::POST,
            "/api/v1/articles",
            &jane,
            json!({ "slug": "x", "language": "en", "document": document("article", "X") }),
        )
        .await
        .expect_error(StatusCode::FORBIDDEN, "account_restricted");
    assert_eq!(
        rejected.body["error"]["details"],
        json!({ "reason": REASON, "expires_at": FAR_FUTURE })
    );
    restrict(&app, &mona, &jane)
        .await
        .expect_error(StatusCode::CONFLICT, "already_restricted");

    let lifted = lift(&app, &mona, id).await.expect(StatusCode::OK);
    let restriction = &lifted.body["restriction"];
    assert_eq!(restriction["state"], "lifted");
    assert_eq!(restriction["end_note"], "Appeal accepted");
    assert_eq!(
        restriction["ended_by"],
        json!({ "id": mona.id(), "username": "mona" })
    );
    assert!(restriction["ended_at"].is_string());
    lift(&app, &mona, id)
        .await
        .expect_error(StatusCode::CONFLICT, "restriction_ended");
    let own = app.read(OWN_RESTRICTION, Some(&jane)).await;
    assert_eq!(own.body, json!({ "restriction": null }));
    app.create_article(&jane, "en").await;

    let entries = app.audit_entries(jane.id()).await;
    let details = json!({ "restriction_id": id, "expires_at": FAR_FUTURE });
    let expected = ["account.restricted", "account.restriction_lifted"].map(|action| {
        (
            action.to_owned(),
            Some(mona.id()),
            "identity".to_owned(),
            details.clone(),
        )
    });
    assert_eq!(entries, expected);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_every_contribution_of_a_restricted_account(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = administrator(&app, "jane").await;
    insert_restriction(&app, &jane, false).await;
    let id = Uuid::now_v7();
    let article = format!("/api/v1/articles/{id}");
    let media = format!("/api/v1/media/{id}");
    let comment = format!("/api/v1/comments/{id}");
    let role = format!("/api/v1/roles/{id}");
    let assignment = format!("/api/v1/identities/{id}/roles/{id}");
    let endpoints = [
        (Method::PUT, "/api/v1/account/badges/featured".to_owned()),
        (Method::PATCH, "/api/v1/account/profile".to_owned()),
        (Method::POST, "/api/v1/articles".to_owned()),
        (Method::POST, format!("{article}/revisions")),
        (Method::POST, format!("{article}/revisions/{id}/restore")),
        (Method::POST, format!("{article}/revisions/{id}/revert")),
        (Method::PUT, format!("{article}/language")),
        (Method::PUT, format!("{article}/slug")),
        (Method::PUT, format!("{article}/text-kind")),
        (Method::PUT, format!("{article}/translation-group")),
        (
            Method::DELETE,
            format!("{article}/translation-group?group_id={id}"),
        ),
        (Method::POST, format!("{article}/discussion/comments")),
        (Method::PATCH, comment.clone()),
        (Method::POST, format!("{comment}/removal")),
        (Method::DELETE, format!("{comment}/removal")),
        (Method::POST, "/api/v1/drafts".to_owned()),
        (Method::PUT, format!("/api/v1/drafts/{id}")),
        (Method::POST, format!("/api/v1/drafts/{id}/publish")),
        (Method::POST, "/api/v1/media".to_owned()),
        (Method::PATCH, media.clone()),
        (Method::POST, format!("{media}/release")),
        (Method::DELETE, format!("{media}/release")),
        (Method::POST, format!("{media}/removal")),
        (Method::POST, "/api/v1/roles".to_owned()),
        (Method::PATCH, role.clone()),
        (Method::DELETE, role.clone()),
        (Method::PUT, format!("{role}/permissions/roles.manage")),
        (Method::DELETE, format!("{role}/permissions/roles.manage")),
        (Method::PUT, assignment.clone()),
        (Method::DELETE, assignment),
        (Method::POST, "/api/v1/redactions".to_owned()),
        (Method::POST, "/api/v1/reports/R-1/events".to_owned()),
        (Method::DELETE, "/api/v1/reports/R-1/case-file".to_owned()),
        (Method::POST, restrictions_path(id)),
        (Method::POST, format!("/api/v1/restrictions/{id}/lift")),
    ];
    for (method, path) in endpoints {
        let response = app.write(method.clone(), &path, &jane, json!({})).await;
        let code = response.body["error"]["code"].as_str().unwrap_or_default();
        assert_eq!(
            (response.status, code),
            (StatusCode::FORBIDDEN, "account_restricted"),
            "{method} {path}"
        );
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn never_receives_the_body_of_a_restricted_account(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let session = app
        .read("/api/v1/auth/session", Some(&jane))
        .await
        .expect(StatusCode::OK);
    let csrf_token = session.body["csrf_token"].as_str().unwrap();
    insert_restriction(&app, &jane, false).await;

    for (path, content_type) in [
        ("/api/v1/articles", "application/json"),
        ("/api/v1/drafts", "application/json"),
        ("/api/v1/media", "image/png"),
    ] {
        let mut request = Request::post(path)
            .header(COOKIE, &jane.cookie)
            .header("x-csrf-token", csrf_token)
            .header(CONTENT_TYPE, content_type)
            .header(CONTENT_LENGTH, "1000")
            .body(Body::from_stream(stream::pending::<
                Result<Bytes, Infallible>,
            >()))
            .unwrap();
        let peer: SocketAddr = "198.51.100.7:50000".parse().unwrap();
        request.extensions_mut().insert(ConnectInfo(peer));
        let response = tokio::time::timeout(RESPONSE_TIMEOUT, app.router.clone().oneshot(request))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{path}");
    }
}

async fn insert_media(app: &TestApp, owner: &Session) -> Uuid {
    let id = Uuid::now_v7();
    let sha256 = [id.into_bytes(), id.into_bytes()].concat();
    sqlx::query(
        "INSERT INTO media_blobs (sha256, byte_size, generation)
         VALUES ($1, 100, gen_random_uuid())",
    )
    .bind(&sha256)
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO media
             (id, owner_id, status, content_type, byte_size, sha256, width, height, license)
         VALUES ($1, $2, 'ready', 'image/png', 100, $3, 10, 10, 'CC0-1.0')",
    )
    .bind(id)
    .bind(owner.user_id)
    .bind(&sha256)
    .execute(&app.pool)
    .await
    .unwrap();
    id
}

async fn publish_profile(app: &TestApp, author: &Session) {
    let draft = json!({ "kind": "profile", "document": document("profile", "Jane") });
    let (method, path, body) = app.prepare_draft(author, draft).await;
    let published = app.write(method, &path, author, body).await;
    assert!(published.status.is_success(), "{}", published.body);
}

async fn set_visibility(app: &TestApp, author: &Session, visibility: &str) -> ApiResponse {
    app.write(
        Method::PUT,
        PROFILE_VISIBILITY,
        author,
        json!({ "visibility": visibility }),
    )
    .await
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_control_of_the_own_account_and_content(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let draft = json!({ "kind": "article", "document": document("article", "Draft") });
    let (_, publish, _) = app.prepare_draft(&jane, draft).await;
    let draft = publish.trim_end_matches("/publish");
    publish_profile(&app, &jane).await;
    let media = insert_media(&app, &jane).await;
    insert_restriction(&app, &jane, false).await;

    set_visibility(&app, &jane, "private")
        .await
        .expect(StatusCode::NO_CONTENT);
    set_visibility(&app, &jane, "public")
        .await
        .expect_error(StatusCode::FORBIDDEN, "account_restricted");
    let own = app
        .read(PROFILE_DOCUMENT, Some(&jane))
        .await
        .expect(StatusCode::OK);
    assert_eq!(own.body["profile_document"]["visibility"], "private");
    let revision = parse_id(&own.body["profile_document"]["revision_id"]);

    for path in [
        format!("{draft}?version=1"),
        format!("/api/v1/media/{media}"),
        format!("{PROFILE_DOCUMENT}?revision_id={revision}"),
    ] {
        app.write(Method::DELETE, &path, &jane, Value::Null)
            .await
            .expect(StatusCode::NO_CONTENT);
    }

    let passwords = json!({
        "current_password": PASSWORD,
        "new_password": "another good passphrase"
    });
    for (method, path, body) in [
        (Method::POST, "/api/v1/account/password", passwords),
        (Method::DELETE, "/api/v1/auth/sessions/others", Value::Null),
        (Method::POST, "/api/v1/auth/logout", Value::Null),
    ] {
        let response = app.write(method, path, &jane, body).await;
        assert!(response.status.is_success(), "{path}: {}", response.body);
    }
}

async fn prepare_contribution(app: &TestApp, author: &Session, kind: &str) -> Change {
    let (method, path, body) = match kind {
        "create" => (
            Method::POST,
            "/api/v1/articles".to_owned(),
            json!({
                "slug": "created",
                "language": "en",
                "document": document("article", "Created"),
                "licence": licence()
            }),
        ),
        "publish the profile" => {
            let draft = json!({ "kind": "profile", "document": document("profile", "Jane") });
            app.prepare_draft(author, draft).await
        }
        "show the profile" => {
            publish_profile(app, author).await;
            set_visibility(app, author, "private")
                .await
                .expect(StatusCode::NO_CONTENT);
            (
                Method::PUT,
                PROFILE_VISIBILITY.to_owned(),
                json!({ "visibility": "public" }),
            )
        }
        "edit the profile" => {
            let profile = app
                .read("/api/v1/account/profile", Some(author))
                .await
                .expect(StatusCode::OK);
            (
                Method::PATCH,
                "/api/v1/account/profile".to_owned(),
                json!({ "version": profile.body["profile"]["version"], "display_name": "Edited" }),
            )
        }
        kind => return app.prepare_change(author, kind).await,
    };
    Change {
        article: Uuid::nil(),
        method,
        path,
        body,
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_contributions_that_started_before_the_restriction(pool: PgPool) {
    let app = TestApp::new(pool);
    let kinds = ARTICLE_CHANGES.into_iter().chain([
        "create",
        "publish the profile",
        "show the profile",
        "edit the profile",
    ]);
    for (index, kind) in kinds.enumerate() {
        let author = app.sign_in(&format!("author{index}")).await;
        let change = prepare_contribution(&app, &author, kind).await;
        let mut restricting = app.pool.begin().await.unwrap();
        sqlx::query("SELECT pg_advisory_xact_lock($1, $2)")
            .bind(CONTRIBUTIONS_LOCK_NAMESPACE)
            .bind(contributions_lock_key(&author))
            .execute(&mut *restricting)
            .await
            .unwrap();
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO account_restrictions (id, identity_id, reason, created_by)
             VALUES ($1, $2, 'Repeated vandalism', gen_random_uuid())",
        )
        .bind(id)
        .bind(author.user_id)
        .execute(&mut *restricting)
        .await
        .unwrap();

        let commit = async {
            app.wait_for_lock_waiters(1).await;
            restricting.commit().await.unwrap();
        };
        let (rejected, ()) = tokio::join!(app.apply(&author, &change), commit);
        assert_eq!(rejected.status, StatusCode::FORBIDDEN, "{kind}");
        assert_eq!(
            rejected.body["error"]["code"], "account_restricted",
            "{kind}"
        );

        end_restriction(&app, id).await;
        let allowed = app.apply(&author, &change).await;
        assert!(allowed.status.is_success(), "{kind}: {}", allowed.body);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn waits_for_a_publication_that_started_before_the_restriction(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["accounts.restrict"]).await;
    let jane = app.sign_in("jane").await;
    let change = app.prepare_change(&jane, "publish").await;
    let mut blocking = app.pool.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM articles WHERE id = $1 FOR UPDATE")
        .bind(change.article)
        .execute(&mut *blocking)
        .await
        .unwrap();

    let restriction = async {
        app.wait_for_lock_waiters(1).await;
        restrict(&app, &mona, &jane).await
    };
    let release = async {
        app.wait_for_lock_waiters(2).await;
        blocking.commit().await.unwrap();
    };
    let (published, restricted, ()) = tokio::join!(app.apply(&jane, &change), restriction, release);

    published.expect(StatusCode::CREATED);
    restricted.expect(StatusCode::CREATED);
}

#[sqlx::test(migrations = "../migrations")]
async fn validates_restrictions(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["accounts.restrict"]).await;
    let jane = app.sign_in("jane").await;
    let path = restrictions_of(&jane);

    let long_note = "a".repeat(5001);
    for (body, field) in [
        (json!({ "reason": " " }), "reason"),
        (json!({ "reason": "Hidden\u{202E}" }), "reason"),
        (json!({ "reason": "a".repeat(1001) }), "reason"),
        (
            json!({ "reason": "a", "internal_note": "" }),
            "internal_note",
        ),
        (
            json!({ "reason": "a", "internal_note": long_note }),
            "internal_note",
        ),
        (
            json!({ "reason": "a", "expires_at": "2020-01-01T00:00:00Z" }),
            "expires_at",
        ),
        (
            json!({ "reason": "a", "expires_at": "2099-02-31T00:00:00Z" }),
            "expires_at",
        ),
        (
            json!({ "reason": "a", "expires_at": "infinity" }),
            "expires_at",
        ),
    ] {
        let response = app
            .write(Method::POST, &path, &mona, body)
            .await
            .expect_error(StatusCode::BAD_REQUEST, "invalid_restriction");
        assert_eq!(response.body["error"]["details"], json!({ "field": field }));
    }
    for body in [json!({}), json!({ "reason": "a", "until": "tomorrow" })] {
        app.write(Method::POST, &path, &mona, body)
            .await
            .expect_error(StatusCode::BAD_REQUEST, "invalid_request_body");
    }
    for query in ["limit=0", "limit=101", "cursor=nope", "state=expired"] {
        app.read(&format!("/api/v1/restrictions?{query}"), Some(&mona))
            .await
            .expect(StatusCode::BAD_REQUEST);
    }
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM account_restrictions")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(rows, 0);
}

async fn make_unverified(app: &TestApp, session: &Session) {
    sqlx::query("UPDATE users SET verification_deadline = now() + interval '1 hour' WHERE id = $1")
        .bind(session.user_id)
        .execute(&app.pool)
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn restricts_only_verified_accounts_and_bots(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["accounts.restrict"]).await;
    let jane = app.sign_in("jane").await;
    make_unverified(&app, &jane).await;
    let bot = Uuid::now_v7();
    sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, 'bot', 'helper')")
        .bind(bot)
        .execute(&app.pool)
        .await
        .unwrap();

    restrict(&app, &mona, &jane)
        .await
        .expect_error(StatusCode::NOT_FOUND, "not_found");
    for path in [
        restrictions_path(Uuid::now_v7()),
        "/api/v1/identities/jane/restrictions".to_owned(),
    ] {
        app.write(Method::POST, &path, &mona, notice(None))
            .await
            .expect_error(StatusCode::NOT_FOUND, "not_found");
        app.read(&path, Some(&mona))
            .await
            .expect(StatusCode::NOT_FOUND);
    }
    lift(&app, &mona, Uuid::now_v7())
        .await
        .expect(StatusCode::NOT_FOUND);
    restrict(&app, &mona, &mona)
        .await
        .expect_error(StatusCode::CONFLICT, "cannot_restrict_self");
    let restricted = app
        .write(Method::POST, &restrictions_path(bot), &mona, notice(None))
        .await
        .expect(StatusCode::CREATED);
    assert!(restricted.body["restriction"]["expires_at"].is_null());
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_the_permission_for_every_operation(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    app.hold(&jane, &["reports.manage", "roles.assign"]).await;
    let john = app.sign_in("john").await;
    let restriction = insert_restriction(&app, &john, false).await;
    let path = restrictions_of(&john);

    for path in [path.as_str(), "/api/v1/restrictions"] {
        app.read(path, Some(&jane))
            .await
            .expect_error(StatusCode::FORBIDDEN, "permission_denied");
        app.read(path, None).await.expect(StatusCode::UNAUTHORIZED);
    }
    app.read(OWN_RESTRICTION, None)
        .await
        .expect(StatusCode::UNAUTHORIZED);
    restrict(&app, &jane, &john)
        .await
        .expect_error(StatusCode::FORBIDDEN, "permission_denied");
    lift(&app, &jane, restriction)
        .await
        .expect_error(StatusCode::FORBIDDEN, "permission_denied");
}

#[sqlx::test(migrations = "../migrations")]
async fn protects_accounts_with_permissions_the_caller_lacks(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["accounts.restrict", "roles.assign"])
        .await;
    let peer = app.sign_in("peer").await;
    let peer_role = app.hold(&peer, &["roles.assign"]).await;
    let stronger = app.sign_in("stronger").await;
    app.hold(&stronger, &["media.remove"]).await;
    let harmless_role = app.hold(&stronger, &["roles.assign"]).await;
    let unknown = app.sign_in("unknown").await;
    app.hold(&unknown, &["articles.retired"]).await;

    restrict(&app, &mona, &peer)
        .await
        .expect(StatusCode::CREATED);
    for target in [&stronger, &unknown] {
        restrict(&app, &mona, target)
            .await
            .expect_error(StatusCode::FORBIDDEN, "permission_denied");
    }

    let restriction = insert_restriction(&app, &stronger, false).await;
    lift(&app, &mona, restriction)
        .await
        .expect_error(StatusCode::FORBIDDEN, "permission_denied");
    for (target, role, status) in [
        (&stronger, harmless_role, StatusCode::FORBIDDEN),
        (&peer, peer_role, StatusCode::NO_CONTENT),
    ] {
        app.write(
            Method::DELETE,
            &format!("/api/v1/identities/{}/roles/{role}", target.id()),
            &mona,
            Value::Null,
        )
        .await
        .expect(status);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn suspends_the_permissions_of_restricted_accounts(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = administrator(&app, "alice").await;
    let bob = administrator(&app, "bob").await;
    let created = restrict(&app, &alice, &bob)
        .await
        .expect(StatusCode::CREATED);
    let restriction = restriction_id(&created);

    let held = app
        .read("/api/v1/account/permissions", Some(&bob))
        .await
        .expect(StatusCode::OK);
    assert_eq!(held.body["permissions"], json!([]));
    assert_eq!(held.body["roles"][0]["name"], "Administrator");
    for path in ["/api/v1/roles", "/api/v1/audit-log", "/api/v1/restrictions"] {
        app.read(path, Some(&bob))
            .await
            .expect_error(StatusCode::FORBIDDEN, "permission_denied");
    }
    lift(&app, &bob, restriction)
        .await
        .expect_error(StatusCode::FORBIDDEN, "account_restricted");

    lift(&app, &alice, restriction).await.expect(StatusCode::OK);
    assert_eq!(
        permissions_of(&app, &bob).await,
        permissions_of(&app, &alice).await
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_an_unrestricted_administrator(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = administrator(&app, "alice").await;
    let bob = administrator(&app, "bob").await;
    let role: Uuid = sqlx::query_scalar("SELECT id FROM roles WHERE name = 'Administrator'")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let created = restrict(&app, &alice, &bob)
        .await
        .expect(StatusCode::CREATED);

    let own_assignment = format!("/api/v1/identities/{}/roles/{role}", alice.id());
    app.write(Method::DELETE, &own_assignment, &alice, Value::Null)
        .await
        .expect_error(StatusCode::CONFLICT, "last_administrator");
    lift(&app, &alice, restriction_id(&created))
        .await
        .expect(StatusCode::OK);

    make_unverified(&app, &alice).await;
    let audited = app.audit_entries(bob.id()).await.len();
    restrict(&app, &alice, &bob)
        .await
        .expect_error(StatusCode::CONFLICT, "last_administrator");
    assert_eq!(app.audit_entries(bob.id()).await.len(), audited);
    assert_eq!(
        app.read(OWN_RESTRICTION, Some(&bob)).await.body,
        json!({ "restriction": null })
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn administrators_cannot_restrict_each_other_at_once(pool: PgPool) {
    let app = TestApp::new(pool);
    let alice = administrator(&app, "alice").await;
    let bob = administrator(&app, "bob").await;

    let (first, second) = tokio::join!(restrict(&app, &alice, &bob), restrict(&app, &bob, &alice));

    let mut statuses = [first.status, second.status];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::CREATED, StatusCode::FORBIDDEN]);
}

async fn restriction_states(app: &TestApp, actor: &Session, target: &Session) -> Vec<String> {
    let history = app
        .read(&restrictions_of(target), Some(actor))
        .await
        .expect(StatusCode::OK);
    history.body["restrictions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            let state = entry["state"].as_str().unwrap();
            if state == "expired" {
                assert_eq!(entry["ended_at"], entry["expires_at"]);
                assert!(entry["ended_by"].is_null());
            }
            state.to_owned()
        })
        .collect()
}

#[sqlx::test(migrations = "../migrations")]
async fn expired_restrictions_have_no_effect_and_can_be_followed(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["accounts.restrict"]).await;
    let jane = app.sign_in("jane").await;
    app.hold(&jane, &["accounts.restrict"]).await;
    let expired = insert_restriction(&app, &jane, true).await;

    app.create_article(&jane, "en").await;
    assert_eq!(
        permissions_of(&app, &jane).await,
        json!(["accounts.restrict"])
    );
    assert_eq!(
        app.read(OWN_RESTRICTION, Some(&jane)).await.body,
        json!({ "restriction": null })
    );
    lift(&app, &mona, expired)
        .await
        .expect_error(StatusCode::CONFLICT, "restriction_ended");
    assert_eq!(restriction_states(&app, &mona, &jane).await, ["expired"]);

    restrict(&app, &mona, &jane)
        .await
        .expect(StatusCode::CREATED);
    assert_eq!(
        restriction_states(&app, &mona, &jane).await,
        ["active", "expired"]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_restrictions_in_pages(pool: PgPool) {
    let app = TestApp::new(pool);
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["accounts.restrict"]).await;
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let expired = insert_restriction(&app, &jane, true).await;
    let first = restriction_id(&restrict(&app, &mona, &jane).await);
    let second = restriction_id(&restrict(&app, &mona, &john).await);

    for (query, expected) in [
        ("", vec![second, first]),
        ("&state=active", vec![second, first]),
        ("&state=all", vec![second, first, expired]),
    ] {
        let mut listed = Vec::new();
        let mut cursor = String::new();
        loop {
            let path = format!("/api/v1/restrictions?limit=1{query}{cursor}");
            let page = app.read(&path, Some(&mona)).await.expect(StatusCode::OK);
            listed.push(parse_id(&page.body["restrictions"][0]["id"]));
            let Some(next) = page.body["next_cursor"].as_str() else {
                break;
            };
            cursor = format!("&cursor={next}");
        }
        assert_eq!(listed, expected, "{query}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn refuses_to_grant_administration_to_restricted_accounts(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let restriction = insert_restriction(&app, &jane, false).await;

    let refused = grant_administrator(&app.pool, "jane").await.unwrap_err();
    assert!(matches!(
        refused,
        GrantAdministratorError::AccountRestricted
    ));
    let roles: i64 = sqlx::query_scalar("SELECT count(*) FROM roles")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(roles, 0);

    end_restriction(&app, restriction).await;
    grant_administrator(&app.pool, "jane").await.unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_the_history_unchangeable(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let id = insert_restriction(&app, &jane, false).await;

    for statement in [
        "UPDATE account_restrictions SET reason = 'Other'",
        "UPDATE account_restrictions SET expires_at = now() + interval '1 hour'",
        "UPDATE account_restrictions
         SET ended_at = now(), ended_by = gen_random_uuid(), reason = 'Other'",
        "DELETE FROM account_restrictions",
        "TRUNCATE account_restrictions",
    ] {
        assert!(
            sqlx::query(statement).execute(&app.pool).await.is_err(),
            "{statement}"
        );
    }
    end_restriction(&app, id).await;
    for statement in [
        "UPDATE account_restrictions SET end_note = 'Later'",
        "UPDATE account_restrictions SET ended_at = NULL, ended_by = NULL",
    ] {
        assert!(
            sqlx::query(statement).execute(&app.pool).await.is_err(),
            "{statement}"
        );
    }
}
