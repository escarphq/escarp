// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

#[allow(dead_code)]
#[path = "common/moderation.rs"]
mod moderation;

use axum::http::{Method, StatusCode, header::CACHE_CONTROL};
use moderation::{ApiResponse, BOT_RULES_VERSION, PASSWORD, Session, TestApp, parse_id};
use rhemon_api::accounts::{
    Registration, RegistrationError, UsernameError, issue_password_reset_by_operator,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

const DESCRIPTION: &str = "Fixes common spelling mistakes.";
const SOURCE: &str = "https://example.org/typobot";

fn bot_body(username: &str) -> Value {
    json!({
        "username": username,
        "description": DESCRIPTION,
        "source_url": SOURCE,
        "rules": { "version": BOT_RULES_VERSION }
    })
}

async fn create_bot(app: &TestApp, owner: &Session, username: &str) -> ApiResponse {
    app.write(Method::POST, "/api/v1/bots", owner, bot_body(username))
        .await
}

async fn new_bot(app: &TestApp, owner: &Session, username: &str) -> Uuid {
    let created = create_bot(app, owner, username)
        .await
        .expect(StatusCode::CREATED);
    parse_id(&created.body["bot"]["id"])
}

fn token_body(scopes: &[&str], expires_in_days: Option<Value>) -> Value {
    let mut body = json!({
        "name": "ci",
        "scopes": scopes,
        "current_password": PASSWORD
    });
    if let Some(expires_in_days) = expires_in_days {
        body["expires_in_days"] = expires_in_days;
    }
    body
}

async fn create_token(app: &TestApp, owner: &Session, bot: Uuid, body: Value) -> ApiResponse {
    app.write(
        Method::POST,
        &format!("/api/v1/bots/{bot}/tokens"),
        owner,
        body,
    )
    .await
}

async fn insert_tokens(app: &TestApp, owner: &Session, bot: Uuid, count: usize) {
    for _ in 0..count {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO bot_tokens
                 (id, bot_id, name, token_hash, last_four, scopes, created_by, expires_at)
             VALUES ($1, $2, 'seeded', $3, 'abcd', '{}', $4, now() + interval '1 day')",
        )
        .bind(id)
        .bind(bot)
        .bind(Sha256::digest(id.as_bytes()).to_vec())
        .bind(owner.user_id)
        .execute(&app.pool)
        .await
        .unwrap();
    }
}

async fn restrict(app: &TestApp, identity: Uuid) {
    sqlx::query(
        "INSERT INTO account_restrictions (id, identity_id, reason, created_by)
         VALUES ($1, $2, 'Vandalism', gen_random_uuid())",
    )
    .bind(Uuid::now_v7())
    .bind(identity)
    .execute(&app.pool)
    .await
    .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn creates_a_bot_and_shows_it_on_its_public_profile(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;

    let created = create_bot(&app, &jane, "Typo_Bot")
        .await
        .expect(StatusCode::CREATED);
    assert_eq!(created.headers[CACHE_CONTROL], "no-store");
    let bot = &created.body["bot"];
    let id = parse_id(&bot["id"]);
    assert_eq!(bot["username"], "typo_bot");
    assert_eq!(bot["owner"], json!({ "id": jane.id(), "username": "jane" }));
    assert_eq!(bot["description"], DESCRIPTION);
    assert_eq!(bot["source_url"], SOURCE);
    assert_eq!(bot["state"], "active");
    assert_eq!(bot["capabilities"], json!([]));
    assert_eq!(bot["open_requests"], json!([]));
    assert_eq!(bot["active_tokens"], 0);
    assert_eq!(bot["rules_version"], BOT_RULES_VERSION);
    assert_eq!(bot["rules_accepted"], true);
    assert_eq!(bot["version"], 1);

    let kind: String = sqlx::query_scalar("SELECT kind FROM identities WHERE id = $1")
        .bind(id)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(kind, "bot");

    let profile = app
        .read("/api/v1/users/typo_bot", None)
        .await
        .expect(StatusCode::OK);
    let user = &profile.body["user"];
    assert_eq!(user["display_name"], "typo_bot");
    assert_eq!(
        user["bot"],
        json!({
            "description": DESCRIPTION,
            "source_url": SOURCE,
            "owner": { "username": "jane" },
            "state": "active",
            "capabilities": [],
            "created_at": bot["created_at"]
        })
    );
    assert!(user["badges"].to_string().contains("\"bot\""));
    let human = app
        .read("/api/v1/users/jane", None)
        .await
        .expect(StatusCode::OK);
    assert!(human.body["user"].get("bot").is_none());

    let own = app
        .read("/api/v1/account/bots", Some(&jane))
        .await
        .expect(StatusCode::OK);
    assert_eq!(own.headers[CACHE_CONTROL], "no-store");
    assert_eq!(own.body["current_rules_version"], BOT_RULES_VERSION);
    assert_eq!(own.body["bots"][0]["id"], id.to_string());

    let entries = app.audit_entries(id).await;
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].0, "bot.created");
    assert_eq!(entries[0].1, Some(jane.id()));
    assert_eq!(
        entries[0].3,
        json!({ "owner_id": jane.id(), "rules_version": BOT_RULES_VERSION })
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn validates_bot_names_rules_and_details(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;

    for (username, code) in [
        ("helper", "invalid_username"),
        ("bo", "invalid_username"),
        ("adminbot", "username_reserved"),
        ("rhemon_bot", "username_reserved"),
        ("bot", "username_reserved"),
    ] {
        create_bot(&app, &jane, username)
            .await
            .expect_error(StatusCode::BAD_REQUEST, code);
    }
    new_bot(&app, &jane, "helperbot").await;
    create_bot(&app, &jane, "HelperBot")
        .await
        .expect_error(StatusCode::CONFLICT, "username_taken");

    let mut outdated = bot_body("otherbot");
    outdated["rules"]["version"] = json!("0");
    app.write(Method::POST, "/api/v1/bots", &jane, outdated)
        .await
        .expect_error(StatusCode::BAD_REQUEST, "rules_not_accepted");
    let mut insecure = bot_body("otherbot");
    insecure["source_url"] = json!("http://example.org");
    app.write(Method::POST, "/api/v1/bots", &jane, insecure)
        .await
        .expect_error(StatusCode::BAD_REQUEST, "invalid_bot");
    let mut blank = bot_body("otherbot");
    blank["description"] = json!("  ");
    app.write(Method::POST, "/api/v1/bots", &jane, blank)
        .await
        .expect_error(StatusCode::BAD_REQUEST, "invalid_bot");

    let registration =
        Registration::parse("jane.bot", None, "janebot@example.com", PASSWORD.to_owned());
    assert_eq!(
        registration.err(),
        Some(RegistrationError::Username(UsernameError::Reserved))
    );
}

async fn insert_old_bot(app: &TestApp, owner: &Session, username: &str) {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO identities (id, kind, username, created_at)
         VALUES ($1, 'bot', $2, now() - interval '2 days')",
    )
    .bind(id)
    .bind(username)
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO bots (id, owner_id, description, rules_version)
         VALUES ($1, $2, 'Old bot', '1')",
    )
    .bind(id)
    .bind(owner.user_id)
    .execute(&app.pool)
    .await
    .unwrap();
}

async fn retire(app: &TestApp, owner: &Session, bot: &Value) {
    let bot = parse_id(bot);
    app.write(
        Method::POST,
        &format!("/api/v1/bots/{bot}/retire"),
        owner,
        Value::Null,
    )
    .await
    .expect(StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_bots_per_owner_even_under_parallel_requests(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;
    for index in 0..3 {
        insert_old_bot(&app, &jane, &format!("old{index}bot")).await;
    }

    let attempts = (0..5).map(|index| {
        let app = app.clone();
        let jane = jane.clone();
        async move { create_bot(&app, &jane, &format!("helper{index}bot")).await }
    });
    let responses = futures_util::future::join_all(attempts).await;
    let created: Vec<&ApiResponse> = responses
        .iter()
        .filter(|response| response.status == StatusCode::CREATED)
        .collect();
    assert_eq!(created.len(), 2);
    for response in responses
        .iter()
        .filter(|response| response.status != StatusCode::CREATED)
    {
        assert_eq!(response.status, StatusCode::CONFLICT);
        assert_eq!(response.body["error"]["code"], "bot_limit_reached");
    }

    retire(&app, &jane, &created[0].body["bot"]["id"]).await;
    let third = create_bot(&app, &jane, "thirdbot")
        .await
        .expect(StatusCode::CREATED);
    retire(&app, &jane, &third.body["bot"]["id"]).await;
    create_bot(&app, &jane, "fourthbot")
        .await
        .expect_error(StatusCode::TOO_MANY_REQUESTS, "creation_limit_reached");
}

#[sqlx::test(migrations = "../migrations")]
async fn hides_foreign_bots_from_owner_endpoints(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;
    let mallory = app.sign_in("mallory").await;
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["bots.manage"]).await;
    let bot = new_bot(&app, &jane, "typobot").await;
    let path = format!("/api/v1/bots/{bot}");

    app.read(&path, Some(&mallory))
        .await
        .expect(StatusCode::NOT_FOUND);
    app.read(&format!("{path}/tokens"), Some(&mallory))
        .await
        .expect(StatusCode::NOT_FOUND);
    for (method, suffix, body) in [
        (
            Method::PATCH,
            "",
            json!({ "version": 1, "description": "Mine" }),
        ),
        (Method::PUT, "/pause", Value::Null),
        (Method::POST, "/retire", Value::Null),
        (Method::DELETE, "/tokens", Value::Null),
        (
            Method::POST,
            "/capability-requests",
            json!({ "capability": "articles.edit", "reason": "Please" }),
        ),
    ] {
        app.write(method.clone(), &format!("{path}{suffix}"), &mallory, body)
            .await
            .expect(StatusCode::NOT_FOUND);
    }
    create_token(&app, &mallory, bot, token_body(&[], None))
        .await
        .expect(StatusCode::NOT_FOUND);
    app.write(
        Method::PATCH,
        &path,
        &mona,
        json!({ "version": 1, "description": "Moderated" }),
    )
    .await
    .expect(StatusCode::NOT_FOUND);

    let viewed = app.read(&path, Some(&mona)).await.expect(StatusCode::OK);
    assert_eq!(viewed.body["bot"]["owner"]["username"], "jane");
    app.read(&path, None).await.expect(StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "../migrations")]
async fn names_moderators_only_to_the_moderation_team(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;
    let mona = app.sign_in("mona").await;
    app.hold(&mona, &["bots.manage"]).await;
    let bot = new_bot(&app, &jane, "typobot").await;
    sqlx::query(
        "INSERT INTO bot_capability_grants (id, bot_id, capability, granted_by)
         VALUES ($1, $2, 'articles.edit', $3)",
    )
    .bind(Uuid::now_v7())
    .bind(bot)
    .bind(mona.id())
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE bots SET disabled_at = now(), disabled_by = $2, disabled_reason = 'Spam'
         WHERE id = $1",
    )
    .bind(bot)
    .bind(mona.id())
    .execute(&app.pool)
    .await
    .unwrap();
    let path = format!("/api/v1/bots/{bot}");

    let owned = app.read(&path, Some(&jane)).await.expect(StatusCode::OK);
    assert_eq!(owned.body["bot"]["disabled"]["reason"], "Spam");
    assert_eq!(owned.body["bot"]["disabled"]["disabled_by"], Value::Null);
    assert_eq!(
        owned.body["bot"]["capabilities"][0]["granted_by"],
        Value::Null
    );
    let listed = app
        .read("/api/v1/account/bots", Some(&jane))
        .await
        .expect(StatusCode::OK);
    assert_eq!(
        listed.body["bots"][0]["disabled"]["disabled_by"],
        Value::Null
    );

    let moderated = app.read(&path, Some(&mona)).await.expect(StatusCode::OK);
    assert_eq!(
        moderated.body["bot"]["disabled"]["disabled_by"]["username"],
        "mona"
    );
    assert_eq!(
        moderated.body["bot"]["capabilities"][0]["granted_by"]["username"],
        "mona"
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn protects_token_and_retirement_history(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;
    let mallory = app.sign_in("mallory").await;
    let bot = new_bot(&app, &jane, "typobot").await;
    insert_tokens(&app, &jane, bot, 1).await;
    let token: Uuid = sqlx::query_scalar("SELECT id FROM bot_tokens WHERE bot_id = $1")
        .bind(bot)
        .fetch_one(&app.pool)
        .await
        .unwrap();

    for statement in [
        "UPDATE bot_tokens SET scopes = '{articles.edit}' WHERE id = $1",
        "UPDATE bot_tokens SET token_hash = sha256(token_hash) WHERE id = $1",
        "UPDATE bot_tokens SET expires_at = NULL WHERE id = $1",
    ] {
        assert!(
            sqlx::query(statement)
                .bind(token)
                .execute(&app.pool)
                .await
                .is_err(),
            "{statement}"
        );
    }
    app.write(
        Method::POST,
        &format!("/api/v1/bots/{bot}/retire"),
        &jane,
        Value::Null,
    )
    .await
    .expect(StatusCode::OK);
    sqlx::query("UPDATE bot_tokens SET last_used_at = now() WHERE id = $1")
        .bind(token)
        .execute(&app.pool)
        .await
        .unwrap();
    for statement in [
        "UPDATE bot_tokens SET revoked_at = NULL, revoked_by = NULL, revocation_reason = NULL
         WHERE id = $1",
        "UPDATE bot_tokens SET revocation_reason = 'owner' WHERE id = $1",
    ] {
        assert!(
            sqlx::query(statement)
                .bind(token)
                .execute(&app.pool)
                .await
                .is_err(),
            "{statement}"
        );
    }
    assert!(
        sqlx::query("UPDATE bots SET retired_at = NULL, retired_by = NULL WHERE id = $1")
            .bind(bot)
            .execute(&app.pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("UPDATE bots SET owner_id = $2 WHERE id = $1")
            .bind(bot)
            .bind(mallory.id())
            .execute(&app.pool)
            .await
            .is_err()
    );
    sqlx::query("UPDATE bots SET description = 'Still describable' WHERE id = $1")
        .bind(bot)
        .execute(&app.pool)
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn creates_tokens_with_password_confirmation(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;
    let bot = new_bot(&app, &jane, "typobot").await;

    let mut wrong = token_body(&["articles.edit"], None);
    wrong["current_password"] = json!("not the password");
    create_token(&app, &jane, bot, wrong)
        .await
        .expect_error(StatusCode::BAD_REQUEST, "incorrect_password");
    for (body, code) in [
        (token_body(&["roles.manage"], None), "invalid_scope"),
        (
            token_body(&["articles.edit", "articles.edit"], None),
            "invalid_scope",
        ),
        (token_body(&[], Some(json!(7))), "invalid_expiry"),
        (token_body(&[], Some(json!(366))), "invalid_expiry"),
    ] {
        create_token(&app, &jane, bot, body)
            .await
            .expect_error(StatusCode::BAD_REQUEST, code);
    }

    let created = create_token(&app, &jane, bot, token_body(&["articles.edit"], None))
        .await
        .expect(StatusCode::CREATED);
    assert_eq!(created.headers[CACHE_CONTROL], "no-store");
    let secret = created.body["secret"].as_str().unwrap().to_owned();
    let token = &created.body["token"];
    assert!(secret.starts_with("rbt_"));
    assert_eq!(secret.len(), 76);
    assert_eq!(token["last_four"], secret[72..]);
    assert_eq!(token["scopes"], json!(["articles.edit"]));
    assert_eq!(token["state"], "active");
    let lifetime: f64 = sqlx::query_scalar(
        "SELECT extract(epoch FROM expires_at - created_at)::float8 FROM bot_tokens",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(lifetime, 90.0 * 24.0 * 3600.0);
    let stored: Vec<u8> = sqlx::query_scalar("SELECT token_hash FROM bot_tokens")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(stored, Sha256::digest(secret.as_bytes()).to_vec());

    let unlimited = create_token(&app, &jane, bot, token_body(&[], Some(Value::Null)))
        .await
        .expect(StatusCode::CREATED);
    assert!(unlimited.body["token"]["expires_at"].is_null());

    let listed = app
        .read(&format!("/api/v1/bots/{bot}/tokens"), Some(&jane))
        .await
        .expect(StatusCode::OK);
    assert_eq!(listed.headers[CACHE_CONTROL], "no-store");
    assert_eq!(listed.body["tokens"].as_array().unwrap().len(), 2);
    assert!(!listed.body.to_string().contains(&secret[4..]));
    let detail = app
        .read(&format!("/api/v1/bots/{bot}"), Some(&jane))
        .await
        .expect(StatusCode::OK);
    assert_eq!(detail.body["bot"]["active_tokens"], 2);

    let entries = app.audit_entries(bot).await;
    let created_entries: Vec<_> = entries
        .iter()
        .filter(|entry| entry.0 == "bot.token_created")
        .collect();
    assert_eq!(created_entries.len(), 2);
    let audit =
        serde_json::to_string(&entries.iter().map(|entry| &entry.3).collect::<Vec<_>>()).unwrap();
    assert!(!audit.contains(&secret[4..]));
    assert!(!audit.contains("\"ci\""));
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_active_tokens_under_parallel_requests(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;
    let bot = new_bot(&app, &jane, "typobot").await;
    insert_tokens(&app, &jane, bot, 4).await;

    let attempts = (0..3).map(|_| {
        let app = app.clone();
        let jane = jane.clone();
        async move { create_token(&app, &jane, bot, token_body(&[], None)).await }
    });
    let responses = futures_util::future::join_all(attempts).await;
    let statuses: Vec<StatusCode> = responses.iter().map(|response| response.status).collect();
    assert_eq!(
        statuses
            .iter()
            .filter(|status| **status == StatusCode::CREATED)
            .count(),
        1,
        "{statuses:?}"
    );
    for response in responses
        .iter()
        .filter(|response| response.status != StatusCode::CREATED)
    {
        assert_eq!(response.body["error"]["code"], "token_limit_reached");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn revokes_tokens_and_retires_bots(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;
    let bot = new_bot(&app, &jane, "typobot").await;
    let first = create_token(&app, &jane, bot, token_body(&[], None))
        .await
        .expect(StatusCode::CREATED);
    let first = parse_id(&first.body["token"]["id"]);
    insert_tokens(&app, &jane, bot, 2).await;
    sqlx::query(
        "INSERT INTO bot_capability_grants (id, bot_id, capability, granted_by)
         VALUES ($1, $2, 'articles.edit', gen_random_uuid())",
    )
    .bind(Uuid::now_v7())
    .bind(bot)
    .execute(&app.pool)
    .await
    .unwrap();

    let token_path = format!("/api/v1/bots/{bot}/tokens/{first}");
    for _ in 0..2 {
        app.write(Method::DELETE, &token_path, &jane, Value::Null)
            .await
            .expect(StatusCode::NO_CONTENT);
    }
    app.write(
        Method::DELETE,
        &format!("/api/v1/bots/{bot}/tokens/{}", Uuid::now_v7()),
        &jane,
        Value::Null,
    )
    .await
    .expect(StatusCode::NOT_FOUND);
    let listed = app
        .read(&format!("/api/v1/bots/{bot}/tokens"), Some(&jane))
        .await
        .expect(StatusCode::OK);
    let revoked = listed.body["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .find(|token| token["id"] == first.to_string())
        .unwrap()
        .clone();
    assert_eq!(revoked["state"], "revoked");
    assert_eq!(revoked["revocation_reason"], "owner");

    let all = app
        .write(
            Method::DELETE,
            &format!("/api/v1/bots/{bot}/tokens"),
            &jane,
            Value::Null,
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(all.body["revoked"], 2);

    let public = app.read("/api/v1/users/typobot", None).await;
    assert_eq!(
        public.body["user"]["bot"]["capabilities"],
        json!(["articles.edit"])
    );
    let retired = app
        .write(
            Method::POST,
            &format!("/api/v1/bots/{bot}/retire"),
            &jane,
            Value::Null,
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(retired.body["bot"]["state"], "retired");
    assert_eq!(retired.body["bot"]["capabilities"], json!([]));
    let public = app.read("/api/v1/users/typobot", None).await;
    assert_eq!(public.body["user"]["bot"]["state"], "retired");
    assert_eq!(public.body["user"]["bot"]["capabilities"], json!([]));

    app.write(
        Method::POST,
        &format!("/api/v1/bots/{bot}/retire"),
        &jane,
        Value::Null,
    )
    .await
    .expect_error(StatusCode::CONFLICT, "bot_retired");
    create_token(&app, &jane, bot, token_body(&[], None))
        .await
        .expect_error(StatusCode::CONFLICT, "bot_retired");
    app.write(
        Method::PATCH,
        &format!("/api/v1/bots/{bot}"),
        &jane,
        json!({ "version": 1, "description": "Back" }),
    )
    .await
    .expect_error(StatusCode::CONFLICT, "bot_retired");

    let actions: Vec<String> = app
        .audit_entries(bot)
        .await
        .into_iter()
        .map(|entry| entry.0)
        .collect();
    assert_eq!(
        actions,
        [
            "bot.created",
            "bot.token_created",
            "bot.token_revoked",
            "bot.tokens_revoked",
            "bot.retired"
        ]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn updates_and_pauses_bots(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;
    let bot = new_bot(&app, &jane, "typobot").await;
    let path = format!("/api/v1/bots/{bot}");

    let updated = app
        .write(
            Method::PATCH,
            &path,
            &jane,
            json!({ "version": 1, "source_url": null }),
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(updated.body["bot"]["description"], DESCRIPTION);
    assert!(updated.body["bot"]["source_url"].is_null());
    assert_eq!(updated.body["bot"]["version"], 2);
    app.write(
        Method::PATCH,
        &path,
        &jane,
        json!({ "version": 1, "description": "Stale" }),
    )
    .await
    .expect_error(StatusCode::CONFLICT, "bot_conflict");
    let described = app
        .write(
            Method::PATCH,
            &path,
            &jane,
            json!({ "version": 2, "description": "Checks links." }),
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(described.body["bot"]["description"], "Checks links.");

    for _ in 0..2 {
        let paused = app
            .write(Method::PUT, &format!("{path}/pause"), &jane, Value::Null)
            .await
            .expect(StatusCode::OK);
        assert_eq!(paused.body["bot"]["state"], "paused");
    }
    let resumed = app
        .write(Method::DELETE, &format!("{path}/pause"), &jane, Value::Null)
        .await
        .expect(StatusCode::OK);
    assert_eq!(resumed.body["bot"]["state"], "active");
}

#[sqlx::test(migrations = "../migrations")]
async fn requests_capabilities_once(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;
    let bot = new_bot(&app, &jane, "typobot").await;
    let path = format!("/api/v1/bots/{bot}/capability-requests");
    let body = json!({ "capability": "articles.edit", "reason": "Fixes typos." });

    let requested = app
        .write(Method::POST, &path, &jane, body.clone())
        .await
        .expect(StatusCode::CREATED);
    assert_eq!(requested.body["request"]["capability"], "articles.edit");
    app.write(Method::POST, &path, &jane, body)
        .await
        .expect_error(StatusCode::CONFLICT, "request_pending");
    app.write(
        Method::POST,
        &path,
        &jane,
        json!({ "capability": "roles.manage", "reason": "Please" }),
    )
    .await
    .expect_error(StatusCode::BAD_REQUEST, "invalid_capability");

    let detail = app
        .read(&format!("/api/v1/bots/{bot}"), Some(&jane))
        .await
        .expect(StatusCode::OK);
    assert_eq!(
        detail.body["bot"]["open_requests"][0]["reason"],
        "Fixes typos."
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn restricted_owners_can_only_stop_their_bots(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;
    let bot = new_bot(&app, &jane, "typobot").await;
    insert_tokens(&app, &jane, bot, 1).await;
    restrict(&app, jane.id()).await;

    create_bot(&app, &jane, "otherbot")
        .await
        .expect_error(StatusCode::FORBIDDEN, "account_restricted");
    create_token(&app, &jane, bot, token_body(&[], None))
        .await
        .expect_error(StatusCode::FORBIDDEN, "account_restricted");
    app.write(
        Method::POST,
        &format!("/api/v1/bots/{bot}/capability-requests"),
        &jane,
        json!({ "capability": "articles.edit", "reason": "Please" }),
    )
    .await
    .expect_error(StatusCode::FORBIDDEN, "account_restricted");

    app.write(
        Method::PUT,
        &format!("/api/v1/bots/{bot}/pause"),
        &jane,
        Value::Null,
    )
    .await
    .expect(StatusCode::OK);
    app.write(
        Method::DELETE,
        &format!("/api/v1/bots/{bot}/pause"),
        &jane,
        Value::Null,
    )
    .await
    .expect_error(StatusCode::FORBIDDEN, "account_restricted");
    app.write(
        Method::DELETE,
        &format!("/api/v1/bots/{bot}/tokens"),
        &jane,
        Value::Null,
    )
    .await
    .expect(StatusCode::OK);
    app.write(
        Method::POST,
        &format!("/api/v1/bots/{bot}/retire"),
        &jane,
        Value::Null,
    )
    .await
    .expect(StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_tokens_confirmed_before_a_credential_change(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;
    app.sign_in("mallory").await;
    let bot = new_bot(&app, &jane, "typobot").await;
    let other_session = app.log_in("jane").await;

    for (session, change) in [
        (
            &jane,
            "UPDATE password_credentials SET password_hash = (
                 SELECT password_hash FROM password_credentials
                 JOIN identities ON identities.id = password_credentials.user_id
                 WHERE identities.username = 'mallory'
             )
             WHERE user_id = $1",
        ),
        (&other_session, "DELETE FROM sessions WHERE user_id = $1"),
    ] {
        let mut credential_change = app.pool.begin().await.unwrap();
        sqlx::query("SELECT 1 FROM users WHERE id = $1 FOR NO KEY UPDATE")
            .bind(jane.id())
            .execute(&mut *credential_change)
            .await
            .unwrap();
        let (created, ()) = tokio::join!(
            create_token(&app, session, bot, token_body(&[], None)),
            async {
                app.wait_for_lock_waiters(1).await;
                sqlx::query(change)
                    .bind(jane.id())
                    .execute(&mut *credential_change)
                    .await
                    .unwrap();
                credential_change.commit().await.unwrap();
            }
        );
        created.expect_error(StatusCode::CONFLICT, "password_changed");
    }
    assert!(token_states(&app, bot).await.is_empty());
}

async fn token_states(app: &TestApp, bot: Uuid) -> Vec<Option<String>> {
    sqlx::query_scalar("SELECT revocation_reason FROM bot_tokens WHERE bot_id = $1 ORDER BY id")
        .bind(bot)
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../migrations")]
async fn password_resets_and_requested_changes_revoke_bot_tokens(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;
    let bot = new_bot(&app, &jane, "typobot").await;
    insert_tokens(&app, &jane, bot, 1).await;

    let kept = app
        .write(
            Method::POST,
            "/api/v1/account/password",
            &jane,
            json!({ "current_password": PASSWORD, "new_password": "a second long passphrase" }),
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(kept.body["revoked_bot_tokens"], 0);
    assert_eq!(token_states(&app, bot).await, [None]);

    let changed = app
        .write(
            Method::POST,
            "/api/v1/account/password",
            &jane,
            json!({
                "current_password": "a second long passphrase",
                "new_password": "a third long passphrase",
                "revoke_bot_tokens": true
            }),
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(changed.body["revoked_bot_tokens"], 1);
    assert_eq!(
        token_states(&app, bot).await,
        [Some("password_change".to_owned())]
    );

    insert_tokens(&app, &jane, bot, 1).await;
    let reset = issue_password_reset_by_operator(&app.pool, "jane", "https://rhemon.test")
        .await
        .unwrap();
    assert_eq!(
        token_states(&app, bot).await[1].as_deref(),
        Some("password_reset")
    );

    insert_tokens(&app, &jane, bot, 1).await;
    let token = reset.link().split("#token=").nth(1).unwrap().to_owned();
    app.write(
        Method::POST,
        "/api/v1/auth/password-reset/confirm",
        &jane,
        json!({ "token": token, "new_password": "a fourth long passphrase" }),
    )
    .await
    .expect(StatusCode::OK);
    assert_eq!(
        token_states(&app, bot).await[2].as_deref(),
        Some("password_reset")
    );
    let actions: Vec<String> = app
        .audit_entries(bot)
        .await
        .into_iter()
        .map(|entry| entry.0)
        .filter(|action| action == "bot.tokens_revoked")
        .collect();
    assert_eq!(actions.len(), 3);
}

async fn insert_bot_with_rules(app: &TestApp, owner: &Session, username: &str) -> Uuid {
    insert_old_bot(app, owner, username).await;
    sqlx::query_scalar("SELECT id FROM identities WHERE username = $1")
        .bind(username)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

async fn accept_rules(app: &TestApp, owner: &Session, bot: Uuid, version: &str) -> ApiResponse {
    app.write(
        Method::PUT,
        &format!("/api/v1/bots/{bot}/rules"),
        owner,
        json!({ "version": version }),
    )
    .await
}

async fn request_edit(app: &TestApp, owner: &Session, bot: Uuid) -> ApiResponse {
    app.write(
        Method::POST,
        &format!("/api/v1/bots/{bot}/capability-requests"),
        owner,
        json!({ "capability": "articles.edit", "reason": "Fixes typos." }),
    )
    .await
}

#[sqlx::test(migrations = "../migrations")]
async fn holds_bots_back_until_the_rules_are_published(pool: PgPool) {
    let app = TestApp::new(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;

    let own = app
        .read("/api/v1/account/bots", Some(&jane))
        .await
        .expect(StatusCode::OK);
    assert_eq!(own.body["current_rules_version"], Value::Null);
    let mut invalid = bot_body("helper");
    invalid["rules"]["version"] = json!("1");
    app.write(Method::POST, "/api/v1/bots", &jane, invalid)
        .await
        .expect_error(StatusCode::CONFLICT, "bot_rules_unavailable");

    let bot = insert_bot_with_rules(&app, &jane, "oldbot").await;
    let own = app
        .read("/api/v1/account/bots", Some(&jane))
        .await
        .expect(StatusCode::OK);
    assert_eq!(own.body["bots"][0]["rules_version"], "1");
    assert_eq!(own.body["bots"][0]["rules_accepted"], false);
    accept_rules(&app, &jane, bot, "1")
        .await
        .expect_error(StatusCode::CONFLICT, "bot_rules_unavailable");
    accept_rules(&app, &john, bot, "1")
        .await
        .expect(StatusCode::NOT_FOUND);
    create_token(&app, &jane, bot, token_body(&[], None))
        .await
        .expect_error(StatusCode::CONFLICT, "bot_rules_outdated");
    request_edit(&app, &jane, bot)
        .await
        .expect_error(StatusCode::CONFLICT, "bot_rules_outdated");

    let detail = app
        .read(&format!("/api/v1/bots/{bot}"), Some(&jane))
        .await
        .expect(StatusCode::OK);
    let updated = app
        .write(
            Method::PATCH,
            &format!("/api/v1/bots/{bot}"),
            &jane,
            json!({
                "version": detail.body["bot"]["version"],
                "description": "Still fixes typos."
            }),
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(updated.body["bot"]["description"], "Still fixes typos.");
    insert_tokens(&app, &jane, bot, 1).await;
    let paused = app
        .write(
            Method::PUT,
            &format!("/api/v1/bots/{bot}/pause"),
            &jane,
            Value::Null,
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(paused.body["bot"]["rules_accepted"], false);
    app.write(
        Method::DELETE,
        &format!("/api/v1/bots/{bot}/pause"),
        &jane,
        Value::Null,
    )
    .await
    .expect(StatusCode::OK);
    app.read(&format!("/api/v1/bots/{bot}/tokens"), Some(&jane))
        .await
        .expect(StatusCode::OK);
    let revoked = app
        .write(
            Method::DELETE,
            &format!("/api/v1/bots/{bot}/tokens"),
            &jane,
            Value::Null,
        )
        .await
        .expect(StatusCode::OK);
    assert_eq!(revoked.body["revoked"], 1);
    app.write(
        Method::POST,
        &format!("/api/v1/bots/{bot}/retire"),
        &jane,
        Value::Null,
    )
    .await
    .expect(StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn owners_accept_the_current_rules_for_each_bot(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;
    let john = app.sign_in("john").await;
    let bot = insert_bot_with_rules(&app, &jane, "oldbot").await;

    let detail = app
        .read(&format!("/api/v1/bots/{bot}"), Some(&jane))
        .await
        .expect(StatusCode::OK);
    assert_eq!(detail.body["bot"]["rules_accepted"], false);
    let version = detail.body["bot"]["version"].as_i64().unwrap();
    create_token(&app, &jane, bot, token_body(&[], None))
        .await
        .expect_error(StatusCode::CONFLICT, "bot_rules_outdated");
    request_edit(&app, &jane, bot)
        .await
        .expect_error(StatusCode::CONFLICT, "bot_rules_outdated");

    accept_rules(&app, &jane, bot, "1")
        .await
        .expect_error(StatusCode::BAD_REQUEST, "rules_not_accepted");
    accept_rules(&app, &john, bot, BOT_RULES_VERSION)
        .await
        .expect(StatusCode::NOT_FOUND);
    accept_rules(&app, &john, bot, "1")
        .await
        .expect(StatusCode::NOT_FOUND);
    let accepted = accept_rules(&app, &jane, bot, BOT_RULES_VERSION)
        .await
        .expect(StatusCode::OK);
    assert_eq!(accepted.headers[CACHE_CONTROL], "no-store");
    assert_eq!(accepted.body["bot"]["rules_version"], BOT_RULES_VERSION);
    assert_eq!(accepted.body["bot"]["rules_accepted"], true);
    assert_eq!(accepted.body["bot"]["version"], version + 1);
    let repeated = accept_rules(&app, &jane, bot, BOT_RULES_VERSION)
        .await
        .expect(StatusCode::OK);
    assert_eq!(repeated.body["bot"]["version"], version + 1);

    let entries: Vec<_> = app
        .audit_entries(bot)
        .await
        .into_iter()
        .filter(|entry| entry.0 == "bot.rules_accepted")
        .collect();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].1, Some(jane.id()));
    assert_eq!(
        entries[0].3,
        json!({
            "owner_id": jane.id(),
            "rules_version": BOT_RULES_VERSION,
            "previous_rules_version": "1"
        })
    );

    create_token(&app, &jane, bot, token_body(&[], None))
        .await
        .expect(StatusCode::CREATED);
    request_edit(&app, &jane, bot)
        .await
        .expect(StatusCode::CREATED);
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_rules_acceptance_from_restricted_owners_and_retired_bots(pool: PgPool) {
    let app = TestApp::with_bot_rules(pool);
    let jane = app.sign_in("jane").await;
    let retired = insert_bot_with_rules(&app, &jane, "retiredbot").await;
    let restricted = insert_bot_with_rules(&app, &jane, "oldbot").await;

    app.write(
        Method::POST,
        &format!("/api/v1/bots/{retired}/retire"),
        &jane,
        Value::Null,
    )
    .await
    .expect(StatusCode::OK);
    accept_rules(&app, &jane, retired, BOT_RULES_VERSION)
        .await
        .expect_error(StatusCode::CONFLICT, "bot_retired");

    restrict(&app, jane.id()).await;
    accept_rules(&app, &jane, restricted, BOT_RULES_VERSION)
        .await
        .expect_error(StatusCode::FORBIDDEN, "account_restricted");
}
