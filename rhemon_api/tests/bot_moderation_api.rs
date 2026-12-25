// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

#[allow(dead_code)]
#[path = "common/moderation.rs"]
mod moderation;

use std::net::SocketAddr;

use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{Method, Request, StatusCode, header::AUTHORIZATION},
};
use moderation::{BOT_RULES_VERSION, Session, TestApp, parse_id};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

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

async fn request_capability(app: &TestApp, owner: &Session, bot: Uuid) -> Uuid {
    let requested = app
        .write(
            Method::POST,
            &format!("/api/v1/bots/{bot}/capability-requests"),
            owner,
            json!({ "capability": "articles.edit", "reason": "Fixes typos in articles." }),
        )
        .await
        .expect(StatusCode::CREATED);
    parse_id(&requested.body["request"]["id"])
}

async fn seed_token(app: &TestApp, owner: &Session, bot: Uuid) -> String {
    let body = format!("rbt_{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let secret = format!("{body}{:08x}", crc32fast::hash(body.as_bytes()));
    sqlx::query(
        "INSERT INTO bot_tokens
             (id, bot_id, name, token_hash, last_four, scopes, created_by, expires_at)
         VALUES ($1, $2, 'ci', $3, $4, '{}', $5, now() + interval '1 day')",
    )
    .bind(Uuid::now_v7())
    .bind(bot)
    .bind(Sha256::digest(secret.as_bytes()).to_vec())
    .bind(&secret[secret.len() - 4..])
    .bind(owner.user_id)
    .execute(&app.pool)
    .await
    .unwrap();
    secret
}

async fn introspect(app: &TestApp, token: &str) -> StatusCode {
    let mut request = Request::builder()
        .uri("/api/v1/bot")
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    request.extensions_mut().insert(ConnectInfo(SocketAddr::new(
        "192.0.2.20".parse().unwrap(),
        50_000,
    )));
    app.router.clone().oneshot(request).await.unwrap().status()
}

fn actions(entries: &[(String, Option<Uuid>, String, Value)]) -> Vec<&str> {
    entries
        .iter()
        .map(|(action, _, _, _)| action.as_str())
        .collect()
}

#[sqlx::test(migrations = "../migrations")]
async fn moderators_grant_and_revoke_capabilities(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["bots.manage"]).await;
    let bot = new_bot(&app, &jane, "typobot").await;
    let request = request_capability(&app, &jane, bot).await;

    let open = app
        .read("/api/v1/bots?request=open", Some(&mona))
        .await
        .expect(StatusCode::OK);
    assert_eq!(open.body["bots"][0]["id"], json!(bot));
    assert_eq!(
        open.body["bots"][0]["open_requests"][0]["id"],
        json!(request)
    );

    let grant_path = format!("/api/v1/bots/{bot}/grants/articles.edit");
    let granted = app
        .write(
            Method::PUT,
            &grant_path,
            &mona,
            json!({ "note": "Reviewed the source." }),
        )
        .await
        .expect(StatusCode::OK);
    let granted = &granted.body["bot"];
    assert_eq!(granted["capabilities"][0]["capability"], "articles.edit");
    assert_eq!(granted["capabilities"][0]["granted_by"]["username"], "mona");
    assert_eq!(granted["capabilities"][0]["note"], "Reviewed the source.");
    assert_eq!(granted["open_requests"], json!([]));
    assert_eq!(granted["last_decisions"][0]["id"], json!(request));
    assert_eq!(granted["last_decisions"][0]["decision"], "granted");
    assert_eq!(
        granted["last_decisions"][0]["decided_by"]["username"],
        "mona"
    );
    app.write(Method::PUT, &grant_path, &mona, Value::Null)
        .await
        .expect(StatusCode::OK);
    let still_open = app
        .read("/api/v1/bots?request=open", Some(&mona))
        .await
        .expect(StatusCode::OK);
    assert_eq!(still_open.body["bots"], json!([]));

    let owned = app
        .read(&format!("/api/v1/bots/{bot}"), Some(&jane))
        .await
        .expect(StatusCode::OK);
    assert_eq!(
        owned.body["bot"]["capabilities"][0]["granted_by"],
        Value::Null
    );
    assert_eq!(
        owned.body["bot"]["last_decisions"][0]["decided_by"],
        Value::Null
    );

    assert_eq!(owned.body["bot"]["ended_capabilities"], json!([]));

    app.write(Method::DELETE, &grant_path, &mona, json!({ "note": 5 }))
        .await
        .expect_error(StatusCode::BAD_REQUEST, "invalid_request_body");
    let revoked = app
        .write(
            Method::DELETE,
            &grant_path,
            &mona,
            json!({ "note": "Edits lacked summaries." }),
        )
        .await
        .expect(StatusCode::OK);
    let revoked = &revoked.body["bot"];
    assert_eq!(revoked["capabilities"], json!([]));
    let ended = &revoked["ended_capabilities"];
    assert_eq!(ended.as_array().unwrap().len(), 1);
    assert_eq!(ended[0]["capability"], "articles.edit");
    assert_eq!(ended[0]["ended_by"]["username"], "mona");
    assert_eq!(ended[0]["note"], "Edits lacked summaries.");
    assert!(ended[0]["granted_at"].is_string());
    assert!(ended[0]["ended_at"].is_string());
    app.write(Method::DELETE, &grant_path, &mona, Value::Null)
        .await
        .expect(StatusCode::OK);

    let owned = app
        .read(&format!("/api/v1/bots/{bot}"), Some(&jane))
        .await
        .expect(StatusCode::OK);
    let ended = &owned.body["bot"]["ended_capabilities"][0];
    assert_eq!(ended["note"], "Edits lacked summaries.");
    assert_eq!(ended["ended_by"], Value::Null);

    let granted_again = app
        .write(Method::PUT, &grant_path, &mona, Value::Null)
        .await
        .expect(StatusCode::OK);
    assert_eq!(granted_again.body["bot"]["ended_capabilities"], json!([]));
    let revoked_again = app
        .write(Method::DELETE, &grant_path, &mona, Value::Null)
        .await
        .expect(StatusCode::OK);
    assert_eq!(
        revoked_again.body["bot"]["ended_capabilities"][0]["note"],
        Value::Null
    );

    let entries = app.audit_entries(bot).await;
    assert_eq!(
        actions(&entries),
        [
            "bot.created",
            "bot.capability_granted",
            "bot.capability_revoked",
            "bot.capability_granted",
            "bot.capability_revoked"
        ]
    );
    assert_eq!(
        entries[1].3,
        json!({ "capability": "articles.edit", "request_id": request })
    );
    assert_eq!(entries[1].1, Some(mona.user_id.as_uuid()));
    for (_, _, _, details) in &entries {
        assert!(!details.to_string().contains("source"));
        assert!(!details.to_string().contains("summaries"));
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn moderators_cannot_grant_or_enable_their_own_bots(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let mona = app.sign_in("mona").await;
    let max = app.sign_in("max").await;
    app.hold(&mona, &["bots.manage"]).await;
    app.hold(&max, &["bots.manage"]).await;
    let bot = new_bot(&app, &mona, "monabot").await;

    app.write(
        Method::PUT,
        &format!("/api/v1/bots/{bot}/grants/articles.create"),
        &mona,
        Value::Null,
    )
    .await
    .expect_error(StatusCode::FORBIDDEN, "cannot_grant_own_bot");
    app.write(
        Method::POST,
        &format!("/api/v1/bots/{bot}/disable"),
        &max,
        json!({ "reason": "Edits too fast." }),
    )
    .await
    .expect(StatusCode::OK);
    app.write(
        Method::POST,
        &format!("/api/v1/bots/{bot}/enable"),
        &mona,
        Value::Null,
    )
    .await
    .expect_error(StatusCode::FORBIDDEN, "cannot_enable_own_bot");
    let enabled = app
        .write(
            Method::POST,
            &format!("/api/v1/bots/{bot}/enable"),
            &max,
            Value::Null,
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(enabled.body["bot"]["state"], "active");
}

#[sqlx::test(migrations = "../migrations")]
async fn declined_requests_explain_the_decision_to_the_owner(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["bots.manage"]).await;
    let bot = new_bot(&app, &jane, "typobot").await;
    let request = request_capability(&app, &jane, bot).await;
    let decline = format!("/api/v1/bots/{bot}/capability-requests/{request}/decline");

    app.write(Method::POST, &decline, &mona, json!({ "note": " " }))
        .await
        .expect_error(StatusCode::BAD_REQUEST, "invalid_note");
    app.write(
        Method::POST,
        &format!(
            "/api/v1/bots/{bot}/capability-requests/{}/decline",
            Uuid::now_v7()
        ),
        &mona,
        json!({ "note": "No." }),
    )
    .await
    .expect(StatusCode::NOT_FOUND);
    app.write(
        Method::POST,
        &decline,
        &mona,
        json!({ "note": "Please describe the edits first." }),
    )
    .await
    .expect(StatusCode::OK);
    app.write(Method::POST, &decline, &mona, json!({ "note": "Again." }))
        .await
        .expect_error(StatusCode::CONFLICT, "request_closed");

    let owned = app
        .read(&format!("/api/v1/bots/{bot}"), Some(&jane))
        .await
        .expect(StatusCode::OK);
    let decision = &owned.body["bot"]["last_decisions"][0];
    assert_eq!(decision["decision"], "declined");
    assert_eq!(decision["note"], "Please describe the edits first.");
    assert_eq!(decision["decided_by"], Value::Null);
    assert_eq!(owned.body["bot"]["open_requests"], json!([]));
    request_capability(&app, &jane, bot).await;

    let entries = app.audit_entries(bot).await;
    assert_eq!(
        actions(&entries),
        ["bot.created", "bot.capability_request_declined"]
    );
    assert!(!entries[1].3.to_string().contains("describe"));
}

#[sqlx::test(migrations = "../migrations")]
async fn disabled_bots_lose_access_until_enabled(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["bots.manage"]).await;
    let bot = new_bot(&app, &jane, "typobot").await;
    let token = seed_token(&app, &jane, bot).await;
    let disable = format!("/api/v1/bots/{bot}/disable");

    app.write(Method::POST, &disable, &mona, json!({ "reason": "" }))
        .await
        .expect_error(StatusCode::BAD_REQUEST, "invalid_reason");
    let disabled = app
        .write(
            Method::POST,
            &disable,
            &mona,
            json!({ "reason": "Reverted by many editors." }),
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(disabled.body["bot"]["state"], "disabled");
    assert_eq!(
        disabled.body["bot"]["disabled"]["disabled_by"]["username"],
        "mona"
    );
    assert_eq!(introspect(&app, &token).await, StatusCode::FORBIDDEN);
    let again = app
        .write(
            Method::POST,
            &disable,
            &mona,
            json!({ "reason": "Another reason." }),
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(
        again.body["bot"]["disabled"]["reason"],
        "Reverted by many editors."
    );
    app.write(
        Method::DELETE,
        &format!("/api/v1/bots/{bot}/pause"),
        &jane,
        Value::Null,
    )
    .await;
    assert_eq!(introspect(&app, &token).await, StatusCode::FORBIDDEN);

    app.write(
        Method::POST,
        &format!("/api/v1/bots/{bot}/enable"),
        &mona,
        Value::Null,
    )
    .await
    .expect(StatusCode::OK);
    app.write(
        Method::POST,
        &format!("/api/v1/bots/{bot}/enable"),
        &mona,
        Value::Null,
    )
    .await
    .expect(StatusCode::OK);
    assert_eq!(introspect(&app, &token).await, StatusCode::OK);

    app.write(
        Method::POST,
        &format!("/api/v1/bots/{bot}/retire"),
        &jane,
        Value::Null,
    )
    .await
    .expect(StatusCode::OK);
    app.write(Method::POST, &disable, &mona, json!({ "reason": "Late." }))
        .await
        .expect_error(StatusCode::CONFLICT, "bot_retired");
    app.write(
        Method::PUT,
        &format!("/api/v1/bots/{bot}/grants/articles.edit"),
        &mona,
        Value::Null,
    )
    .await
    .expect_error(StatusCode::CONFLICT, "bot_retired");

    let entries = app.audit_entries(bot).await;
    assert_eq!(
        actions(&entries),
        ["bot.created", "bot.disabled", "bot.enabled", "bot.retired"]
    );
    assert_eq!(entries[1].3, json!({ "owner_id": jane.user_id }));
}

#[sqlx::test(migrations = "../migrations")]
async fn only_the_moderation_team_lists_and_moderates_bots(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["bots.manage"]).await;
    let first = new_bot(&app, &jane, "firstbot").await;
    let second = new_bot(&app, &jane, "secondbot").await;
    let third = new_bot(&app, &john, "thirdbot").await;

    app.read("/api/v1/bots", None)
        .await
        .expect(StatusCode::UNAUTHORIZED);
    app.read("/api/v1/bots", Some(&jane))
        .await
        .expect_error(StatusCode::FORBIDDEN, "permission_denied");
    for (method, path, body) in [
        (
            Method::PUT,
            format!("/api/v1/bots/{third}/grants/articles.edit"),
            Value::Null,
        ),
        (
            Method::DELETE,
            format!("/api/v1/bots/{third}/grants/articles.edit"),
            Value::Null,
        ),
        (
            Method::POST,
            format!("/api/v1/bots/{third}/disable"),
            json!({ "reason": "Mine now." }),
        ),
        (
            Method::POST,
            format!("/api/v1/bots/{third}/enable"),
            Value::Null,
        ),
    ] {
        app.write(method, &path, &jane, body)
            .await
            .expect_error(StatusCode::FORBIDDEN, "permission_denied");
    }
    app.write(
        Method::PUT,
        &format!("/api/v1/bots/{third}/grants/articles.delete"),
        &mona,
        Value::Null,
    )
    .await
    .expect(StatusCode::NOT_FOUND);
    app.write(
        Method::PUT,
        &format!("/api/v1/bots/{}/grants/articles.edit", Uuid::now_v7()),
        &mona,
        Value::Null,
    )
    .await
    .expect(StatusCode::NOT_FOUND);
    app.write(
        Method::PUT,
        &format!("/api/v1/bots/{third}/grants/articles.edit"),
        &mona,
        json!({ "note": 5 }),
    )
    .await
    .expect_error(StatusCode::BAD_REQUEST, "invalid_request_body");

    let first_page = app
        .read(
            &format!("/api/v1/bots?owner={}&limit=1", jane.user_id.as_uuid()),
            Some(&mona),
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(first_page.body["bots"][0]["id"], json!(second));
    let cursor = first_page.body["next_cursor"].as_str().unwrap();
    let second_page = app
        .read(
            &format!(
                "/api/v1/bots?owner={}&limit=1&cursor={cursor}",
                jane.user_id.as_uuid()
            ),
            Some(&mona),
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(second_page.body["bots"][0]["id"], json!(first));
    assert_eq!(second_page.body["next_cursor"], Value::Null);

    app.write(
        Method::PUT,
        &format!("/api/v1/bots/{first}/pause"),
        &jane,
        Value::Null,
    )
    .await
    .expect(StatusCode::OK);
    let paused = app
        .read("/api/v1/bots?state=paused", Some(&mona))
        .await
        .expect(StatusCode::OK);
    assert_eq!(paused.body["bots"].as_array().unwrap().len(), 1);
    assert_eq!(paused.body["bots"][0]["id"], json!(first));
    sqlx::query("DELETE FROM role_assignments WHERE identity_id = $1")
        .bind(mona.user_id.as_uuid())
        .execute(&app.pool)
        .await
        .unwrap();
    app.write(
        Method::POST,
        &format!("/api/v1/bots/{third}/disable"),
        &mona,
        json!({ "reason": "Too late." }),
    )
    .await
    .expect_error(StatusCode::FORBIDDEN, "permission_denied");
    app.read("/api/v1/bots", Some(&mona))
        .await
        .expect_error(StatusCode::FORBIDDEN, "permission_denied");
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_invalid_bot_list_filters(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["bots.manage"]).await;
    for query in ["state=gone", "request=closed", "owner=jane"] {
        app.read(&format!("/api/v1/bots?{query}"), Some(&mona))
            .await
            .expect_error(StatusCode::BAD_REQUEST, "invalid_query");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn moderators_cannot_grant_bots_without_current_rules(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["bots.manage"]).await;
    let bot = new_bot(&app, &jane, "typobot").await;
    app.write(
        Method::PUT,
        &format!("/api/v1/bots/{bot}/grants/articles.create"),
        &mona,
        Value::Null,
    )
    .await
    .expect(StatusCode::OK);
    let request = request_capability(&app, &jane, bot).await;
    sqlx::query("UPDATE bots SET rules_version = '1' WHERE id = $1")
        .bind(bot)
        .execute(&app.pool)
        .await
        .unwrap();

    let listed = app
        .read("/api/v1/bots?request=open", Some(&mona))
        .await
        .expect(StatusCode::OK);
    assert_eq!(listed.body["bots"][0]["rules_accepted"], false);
    app.write(
        Method::PUT,
        &format!("/api/v1/bots/{bot}/grants/articles.edit"),
        &mona,
        Value::Null,
    )
    .await
    .expect_error(StatusCode::CONFLICT, "bot_rules_outdated");
    let revoked = app
        .write(
            Method::DELETE,
            &format!("/api/v1/bots/{bot}/grants/articles.create"),
            &mona,
            Value::Null,
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(revoked.body["bot"]["capabilities"], json!([]));

    let disabled = app
        .write(
            Method::POST,
            &format!("/api/v1/bots/{bot}/disable"),
            &mona,
            json!({ "reason": "Reverted by many editors." }),
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(disabled.body["bot"]["rules_accepted"], false);
    app.write(
        Method::POST,
        &format!("/api/v1/bots/{bot}/enable"),
        &mona,
        Value::Null,
    )
    .await
    .expect(StatusCode::OK);
    let declined = app
        .write(
            Method::POST,
            &format!("/api/v1/bots/{bot}/capability-requests/{request}/decline"),
            &mona,
            json!({ "note": "Accept the current bot rules first." }),
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(declined.body["bot"]["open_requests"], json!([]));
}
