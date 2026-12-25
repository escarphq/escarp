// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

#[allow(dead_code)]
#[path = "common/moderation.rs"]
mod moderation;

use std::{collections::HashSet, net::SocketAddr, sync::Arc, time::Duration};

use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{
        Method, Request, Response, StatusCode,
        header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE, COOKIE, RETRY_AFTER},
    },
};
use http_body_util::BodyExt;
use moderation::{ApiResponse, Session, TestApp, document, licence, parse_id};
use rhemon_api::{
    app::build_router,
    client_ip::TrustedProxies,
    config::{
        ArticleConfig, DraftConfig, EmailVerificationConfig, RegistrationConfig, SessionConfig,
    },
    permissions::grant_administrator,
    redactions::RedactionRegister,
    state::AppState,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tempfile::TempDir;
use tower::ServiceExt;
use uuid::Uuid;

const EXPORT: &str = "/api/v1/account/export";
const CLIENT: &str = "198.51.100.7";
const UNLIMITED_REQUESTS: u32 = 1_000;
const REGISTER_TIMEOUT: Duration = Duration::from_secs(3600);
const EXPORTS_PER_HOUR: usize = 5;
const RUNNING_EXPORTS: usize = 4;
const MANY_ROWS: i32 = 205;
const WAIT_ATTEMPTS: u32 = 400;
const WAIT_STEP: Duration = Duration::from_millis(25);
const SECRET: &str = "Secret sentence about a private person.";

const ROOT: &str = "00000000-0000-7000-8000-000000000001";
const HEADING: &str = "00000000-0000-7000-8000-000000000002";
const INTRO: &str = "00000000-0000-7000-8000-000000000003";
const PARAGRAPH: &str = "00000000-0000-7000-8000-000000000004";
const FRESH_PARAGRAPH: &str = "00000000-0000-7000-8000-0000000000cc";
const FRESH_CONNECTOR: &str = "00000000-0000-7000-8000-0000000000cd";

const SECTIONS: [&str; 25] = [
    "format",
    "version",
    "exported_at",
    "account",
    "profile",
    "profile_document",
    "roles",
    "badges",
    "sessions",
    "licence_consents",
    "restrictions",
    "admission",
    "invitation",
    "bots",
    "bot_licence_consents",
    "bot_capability_requests",
    "bot_capability_grants",
    "bot_tokens",
    "media",
    "revisions",
    "article_changes",
    "drafts",
    "comments",
    "watchlist",
    "notifications_read_until",
];

const MANY_ROWS_STATEMENTS: [&str; 12] = [
    "WITH new_roles AS (
         INSERT INTO roles (id, name)
         SELECT gen_random_uuid(), 'Role ' || number FROM generate_series(1, $4) AS number
         RETURNING id
     )
     INSERT INTO role_assignments (identity_id, role_id)
     SELECT $1, id FROM new_roles WHERE $2::uuid <> $3::uuid",
    "INSERT INTO identity_badges
         (id, identity_id, badge, origin, awarded_at, ended_at, end_reason)
     SELECT gen_random_uuid(), $1, 'staff', 'system', now() - number * interval '1 day',
            now(), 'superseded'
     FROM generate_series(1, $4) AS number WHERE $2::uuid <> $3::uuid",
    "INSERT INTO sessions
         (id, user_id, token_hash, created_at, expires_at, absolute_expires_at)
     SELECT gen_random_uuid(), $1, sha256(number::text::bytea),
            now() - number * interval '1 minute', now() + interval '1 day',
            now() + interval '1 day'
     FROM generate_series(1, $4) AS number WHERE $2::uuid <> $3::uuid",
    "INSERT INTO article_licence_consents
         (id, account_id, article_id, licence_key, terms_version, revision_id)
     SELECT gen_random_uuid(), $1, $2, 'CC-BY-SA-4.0', 'terms-' || number, $3
     FROM generate_series(1, $4) AS number",
    "INSERT INTO profile_licence_consents (id, account_id, licence_key, terms_version)
     SELECT gen_random_uuid(), $1, 'CC-BY-SA-4.0', 'terms-' || number
     FROM generate_series(1, $4) AS number WHERE $2::uuid <> $3::uuid",
    "INSERT INTO account_restrictions
         (id, identity_id, reason, created_by, created_at, ended_at, ended_by)
     SELECT gen_random_uuid(), $1, 'Reason ' || number, $2, now() - interval '1 day', now(), $3
     FROM generate_series(1, $4) AS number",
    "INSERT INTO media (id, owner_id, status, byte_size)
     SELECT gen_random_uuid(), $1, 'uploading', 100
     FROM generate_series(1, $4) AS number WHERE $2::uuid <> $3::uuid",
    "INSERT INTO article_revisions
         (id, article_id, parent_revision_id, author_identity_id, summary, schema_version,
          document)
     SELECT gen_random_uuid(), $2, $3, $1, 'Edit ' || number, 1, '{}'
     FROM generate_series(1, $4) AS number",
    "INSERT INTO article_text_kind_changes
         (id, article_id, previous_text_kind, text_kind, actor_id, after_revision_id)
     SELECT gen_random_uuid(), $2, 'article', 'essay', $1, $3
     FROM generate_series(1, $4) AS number",
    "WITH new_drafts AS (
         INSERT INTO document_drafts
             (id, owner_id, kind, schema_version, document, document_bytes)
         SELECT gen_random_uuid(), $1, 'article', 1, to_jsonb(number), 1
         FROM generate_series(1, $4) AS number
         RETURNING id
     )
     INSERT INTO article_drafts (draft_id, kind, owner_id, language)
     SELECT id, 'article', $1, 'en' FROM new_drafts WHERE $2::uuid <> $3::uuid",
    "INSERT INTO article_comments (id, article_id, author_identity_id, body)
     SELECT gen_random_uuid(), $2, $1, '[]'
     FROM generate_series(1, $4) AS number WHERE $2::uuid <> $3::uuid",
    "INSERT INTO article_watches (identity_id, article_id)
     SELECT $1, gen_random_uuid()
     FROM generate_series(1, $4) AS number WHERE $2::uuid <> $3::uuid",
];

fn new_app(pool: PgPool) -> (TestApp, TempDir) {
    let sessions = SessionConfig {
        login_rate_limit_requests: UNLIMITED_REQUESTS,
        login_identifier_limit: UNLIMITED_REQUESTS,
        ..SessionConfig::default()
    };
    let directory = tempfile::tempdir().unwrap();
    let register = RedactionRegister::local(directory.path(), REGISTER_TIMEOUT).unwrap();
    let state = AppState::new(
        pool.clone(),
        &RegistrationConfig::default(),
        &EmailVerificationConfig::default(),
        &sessions,
        &ArticleConfig::default(),
        TrustedProxies::default(),
        None,
    )
    .with_drafts(&DraftConfig::default())
    .with_redaction_register(Arc::new(register));
    let app = TestApp {
        router: build_router(state),
        pool,
    };
    (app, directory)
}

fn article_document(text: &str, paragraph: &str) -> Value {
    json!({
        "schema": 1,
        "root": ROOT,
        "nodes": {
            ROOT: { "type": "article", "children": [HEADING, INTRO] },
            HEADING: { "type": "heading", "content": [{ "type": "text", "text": "Rhemon" }] },
            INTRO: {
                "type": "text",
                "blocks": [{
                    "type": "paragraph",
                    "id": paragraph,
                    "content": [{ "type": "text", "text": text }]
                }]
            }
        }
    })
}

fn comment_body(text: &str) -> Value {
    json!([{ "type": "paragraph", "content": [{ "type": "text", "text": text }] }])
}

async fn start_export(app: &TestApp, session: &Session) -> Response<Body> {
    let mut request = Request::get(EXPORT)
        .header(COOKIE, &session.cookie)
        .body(Body::empty())
        .unwrap();
    let peer = SocketAddr::new(CLIENT.parse().unwrap(), 50_000);
    request.extensions_mut().insert(ConnectInfo(peer));
    app.router.clone().oneshot(request).await.unwrap()
}

async fn export_account(app: &TestApp, session: &Session) -> Value {
    let export = app
        .read(EXPORT, Some(session))
        .await
        .expect(StatusCode::OK)
        .body;
    assert!(export.is_object(), "the export is not valid JSON");
    export
}

fn entries<'export>(export: &'export Value, section: &str) -> &'export [Value] {
    export[section].as_array().unwrap()
}

fn entry_with_id(export: &Value, section: &str, id: Uuid) -> Value {
    entries(export, section)
        .iter()
        .find(|entry| entry["id"] == id.to_string())
        .unwrap_or_else(|| panic!("{section} lacks {id}"))
        .clone()
}

fn entry_ids(entries: &[Value]) -> Vec<Value> {
    entries.iter().map(|entry| entry["id"].clone()).collect()
}

#[track_caller]
fn assert_is_timestamp(value: &Value) {
    let text = value.as_str().unwrap();
    assert!(text.contains('T') && text.ends_with('Z'), "{text}");
}

async fn restrict(app: &TestApp, account: &Session, moderator: &Session, ended: bool) {
    sqlx::query(
        "INSERT INTO account_restrictions
             (id, identity_id, reason, internal_note, created_by, created_at,
              ended_at, ended_by, end_note)
         VALUES ($1, $2, 'Repeated vandalism', 'Internal restriction note', $3,
                 now() - interval '2 hours',
                 CASE WHEN $4 THEN now() - interval '1 hour' END,
                 CASE WHEN $4 THEN $3 END,
                 CASE WHEN $4 THEN 'Internal end note' END)",
    )
    .bind(Uuid::now_v7())
    .bind(account.user_id)
    .bind(moderator.user_id)
    .bind(ended)
    .execute(&app.pool)
    .await
    .unwrap();
}

async fn redeem_invitation(app: &TestApp, account: &Session, creator: &Session) -> Uuid {
    let invitation = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO instance_invitations
             (id, code_hash, kind, email_address, normalized_email_address, note, created_by,
              redeemed_at, redeemed_by)
         VALUES ($1, sha256('redeemed'), 'personal', 'Bound@example.net', 'bound@example.net',
                 'Internal invitation note', $2, now(), $3)",
    )
    .bind(invitation)
    .bind(creator.user_id)
    .bind(account.user_id)
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO instance_admissions (identity_id, source, invitation_id)
         VALUES ($1, 'invitation', $2)",
    )
    .bind(account.user_id)
    .bind(invitation)
    .execute(&app.pool)
    .await
    .unwrap();
    invitation
}

async fn insert_media(app: &TestApp, owner: &Session, removed: bool) -> Uuid {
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
             (id, owner_id, status, content_type, byte_size, sha256, width, height, license,
              description, creator, released_at, removed_at, removal_reason)
         VALUES ($1, $2, CASE WHEN $4 THEN 'removed' ELSE 'ready' END, 'image/png', 100, $3,
                 10, 20, 'CC-BY-4.0', CASE WHEN $4 THEN 'Removed text' ELSE 'A map' END,
                 'Ada', now(), CASE WHEN $4 THEN now() END, CASE WHEN $4 THEN 'other' END)",
    )
    .bind(id)
    .bind(owner.user_id)
    .bind(&sha256)
    .bind(removed)
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO media_variants
             (media_id, name, content_type, width, height, byte_size, sha256)
         VALUES ($1, 'small', 'image/webp', 10, 20, 100, $2)",
    )
    .bind(id)
    .bind(&sha256)
    .execute(&app.pool)
    .await
    .unwrap();
    id
}

async fn create_comment(
    app: &TestApp,
    author: &Session,
    article: Uuid,
    parent: Option<Uuid>,
    text: &str,
) -> Uuid {
    let id = Uuid::now_v7();
    app.write(
        Method::POST,
        &format!("/api/v1/articles/{article}/discussion/comments"),
        author,
        json!({ "id": id, "body": comment_body(text), "parent_id": parent }),
    )
    .await
    .expect(StatusCode::CREATED);
    id
}

async fn watch(app: &TestApp, account: &Session, article: Uuid) {
    let path = format!("/api/v1/account/watchlist/{article}");
    let watched = app.write(Method::PUT, &path, account, Value::Null).await;
    assert!(watched.status.is_success(), "{}", watched.body);
}

async fn create_draft(app: &TestApp, owner: &Session, draft: Value) -> Uuid {
    let created = app
        .write(Method::POST, "/api/v1/drafts", owner, draft)
        .await
        .expect(StatusCode::CREATED);
    parse_id(&created.body["draft"]["id"])
}

async fn publish_article(
    app: &TestApp,
    author: &Session,
    summary: &str,
    document: Value,
) -> (Uuid, Uuid) {
    let created = app
        .write(
            Method::POST,
            "/api/v1/articles",
            author,
            json!({
                "slug": "subject",
                "language": "en",
                "summary": summary,
                "document": document,
                "licence": licence()
            }),
        )
        .await
        .expect(StatusCode::CREATED);
    (
        parse_id(&created.body["id"]),
        parse_id(&created.body["revision"]["id"]),
    )
}

async fn publish_profile(app: &TestApp, author: &Session) {
    let draft = json!({ "kind": "profile", "document": document("profile", "Ada") });
    let (method, path, body) = app.prepare_draft(author, draft).await;
    let published = app.write(method, &path, author, body).await;
    assert!(published.status.is_success(), "{}", published.body);
}

async fn complete_profile(app: &TestApp, account: &Session, avatar: Uuid) {
    sqlx::query(
        "UPDATE profiles SET biography = 'Mathematician', avatar_media_id = $2
         WHERE identity_id = $1",
    )
    .bind(account.user_id)
    .bind(avatar)
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO identity_badges (id, identity_id, badge, origin, featured)
         VALUES (gen_random_uuid(), $1, 'studio_creator', 'system', true)",
    )
    .bind(account.user_id)
    .execute(&app.pool)
    .await
    .unwrap();
}

async fn replace_draft_document(app: &TestApp, draft: Uuid, document: Value) {
    sqlx::query("UPDATE document_drafts SET document = $2 WHERE id = $1")
        .bind(draft)
        .bind(document)
        .execute(&app.pool)
        .await
        .unwrap();
}

async fn insert_long_comments(app: &TestApp, author: &Session, article: Uuid) {
    sqlx::query(
        "INSERT INTO article_comments (id, article_id, author_identity_id, body)
         SELECT gen_random_uuid(), $1, $2,
                jsonb_build_array(jsonb_build_object(
                    'type', 'paragraph', 'text', number || repeat('a', 2000)))
         FROM generate_series(1, $3) AS number",
    )
    .bind(article)
    .bind(author.user_id)
    .bind(MANY_ROWS)
    .execute(&app.pool)
    .await
    .unwrap();
}

async fn insert_many_rows(app: &TestApp, account: &Session, article: Uuid, revision: Uuid) {
    let mut transaction = app.pool.begin().await.unwrap();
    sqlx::query("SET LOCAL session_replication_role = 'replica'")
        .execute(&mut *transaction)
        .await
        .unwrap();
    for statement in MANY_ROWS_STATEMENTS {
        sqlx::query(statement)
            .bind(account.user_id)
            .bind(article)
            .bind(revision)
            .bind(MANY_ROWS)
            .execute(&mut *transaction)
            .await
            .unwrap_or_else(|error| panic!("{error}: {statement}"));
    }
    transaction.commit().await.unwrap();
}

async fn redact(app: &TestApp, administrator: &Session, article: Uuid, targets: Value) {
    let mut request = json!({
        "id": Uuid::now_v7(),
        "category": "privacy",
        "case_reference": "T-2027-004",
        "dry_run": true,
        "subject": { "type": "article", "id": article },
        "targets": targets
    });
    let path = "/api/v1/redactions";
    let preview = app
        .write(Method::POST, path, administrator, request.clone())
        .await
        .expect(StatusCode::OK);
    request["dry_run"] = json!(false);
    request["confirm_irreversible"] = json!(true);
    request["dry_run_digest"] = preview.body["dry_run_digest"].clone();
    app.write(Method::POST, path, administrator, request)
        .await
        .expect(StatusCode::CREATED);
}

async fn wait_until_connections_are_idle(pool: &PgPool) {
    for _ in 0..WAIT_ATTEMPTS {
        if usize::try_from(pool.size()).unwrap() == pool.num_idle() {
            return;
        }
        tokio::time::sleep(WAIT_STEP).await;
    }
    panic!("a stalled export holds a database connection");
}

async fn wait_for_free_export(app: &TestApp, session: &Session) -> ApiResponse {
    for _ in 0..WAIT_ATTEMPTS {
        let response = app.read(EXPORT, Some(session)).await;
        if response.status != StatusCode::SERVICE_UNAVAILABLE {
            return response;
        }
        tokio::time::sleep(WAIT_STEP).await;
    }
    panic!("the finished export was not released");
}

#[sqlx::test(migrations = "../migrations")]
async fn exports_the_account_and_its_profile(pool: PgPool) {
    let (app, _register) = new_app(pool);
    let ada = app.sign_in("ada.lovelace").await;
    let grace = app.sign_in("grace").await;
    publish_profile(&app, &ada).await;
    let role = app.hold(&ada, &["discussions.moderate"]).await;
    let media = insert_media(&app, &ada, false).await;
    let removed_media = insert_media(&app, &ada, true).await;
    complete_profile(&app, &ada, media).await;
    restrict(&app, &ada, &grace, true).await;
    redeem_invitation(&app, &ada, &grace).await;
    sqlx::query("UPDATE sessions SET user_agent = 'Example Browser' WHERE user_id = $1")
        .bind(ada.user_id)
        .execute(&app.pool)
        .await
        .unwrap();

    let response = app.read(EXPORT, Some(&ada)).await.expect(StatusCode::OK);
    assert_eq!(response.headers[CONTENT_TYPE], "application/json");
    assert_eq!(response.headers[CACHE_CONTROL], "no-store");
    assert_eq!(
        response.headers[CONTENT_DISPOSITION],
        "attachment; filename=\"rhemon-export-ada.lovelace.json\""
    );

    let export = response.body;
    let names: HashSet<&str> = export
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(names, HashSet::from(SECTIONS));
    assert_eq!(export["format"], "rhemon-account-export");
    assert_eq!(export["version"], 1);
    assert_is_timestamp(&export["exported_at"]);

    assert_eq!(export["account"]["id"], ada.id().to_string());
    assert_eq!(export["account"]["username"], "ada.lovelace");
    assert_is_timestamp(&export["account"]["created_at"]);
    let addresses = export["account"]["email_addresses"].as_array().unwrap();
    assert_eq!(addresses.len(), 1);
    assert_eq!(addresses[0]["address"], "ada.lovelace@example.com");
    assert_eq!(addresses[0]["is_primary"], true);
    assert_is_timestamp(&addresses[0]["verified_at"]);
    assert_eq!(
        export["profile"],
        json!({
            "display_name": "ada.lovelace",
            "biography": "Mathematician",
            "avatar_media_id": media,
            "featured_badges": ["studio_creator"]
        })
    );
    let profile_document = &export["profile_document"];
    assert_eq!(profile_document["visibility"], "public");
    assert_is_timestamp(&profile_document["updated_at"]);
    assert_eq!(profile_document["document"]["root"], ROOT);
    assert!(profile_document["language"].is_string());

    let roles = entries(&export, "roles");
    assert_eq!(roles.len(), 1);
    assert_eq!(roles[0]["id"], role.to_string());
    assert_is_timestamp(&roles[0]["assigned_at"]);
    let badges = entries(&export, "badges");
    assert_eq!(badges.len(), 1);
    assert_eq!(badges[0]["badge"], "studio_creator");
    assert_is_timestamp(&badges[0]["awarded_at"]);
    assert_eq!(badges[0]["ended_at"], Value::Null);
    let sessions = entries(&export, "sessions");
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].as_object().unwrap().len(), 4);
    assert_eq!(sessions[0]["user_agent"], "Example Browser");
    for name in ["created_at", "last_used_at", "expires_at"] {
        assert_is_timestamp(&sessions[0][name]);
    }
    let restrictions = entries(&export, "restrictions");
    assert_eq!(restrictions.len(), 1);
    assert_eq!(restrictions[0].as_object().unwrap().len(), 4);
    assert_eq!(restrictions[0]["reason"], "Repeated vandalism");
    assert_is_timestamp(&restrictions[0]["ended_at"]);

    for (section, name, value, time) in [
        ("admission", "source", "invitation", "granted_at"),
        ("invitation", "kind", "personal", "redeemed_at"),
    ] {
        assert_eq!(export[section].as_object().unwrap().len(), 2, "{section}");
        assert_eq!(export[section][name], value);
        assert_is_timestamp(&export[section][time]);
    }

    assert_eq!(entries(&export, "media").len(), 2);
    let ready = entry_with_id(&export, "media", media);
    assert_eq!(ready["status"], "ready");
    assert_eq!(ready["attribution"]["description"], "A map");
    assert_eq!(ready["attribution"]["license"], "CC-BY-4.0");
    let variant = ready["variants"][0]["url"].as_str().unwrap();
    assert!(variant.contains(&media.to_string()), "{variant}");
    let removed = entry_with_id(&export, "media", removed_media);
    assert_eq!(removed["status"], "removed");
    assert_eq!(removed["attribution"], Value::Null);
    assert_eq!(removed["variants"], json!([]));
}

#[sqlx::test(migrations = "../migrations")]
async fn exports_the_contributions_of_the_account(pool: PgPool) {
    let (app, _register) = new_app(pool);
    let ada = app.sign_in("ada").await;
    let grace = app.sign_in("grace").await;
    let (article, revision) = publish_article(
        &app,
        &ada,
        "Create article",
        article_document("Text.", PARAGRAPH),
    )
    .await;
    publish_profile(&app, &ada).await;
    let draft_document = document("article", "Unpublished");
    let draft = create_draft(
        &app,
        &ada,
        json!({
            "kind": "article",
            "article_id": article,
            "base_revision_id": revision,
            "document": draft_document
        }),
    )
    .await;
    let new_draft = create_draft(
        &app,
        &ada,
        json!({
            "kind": "article",
            "slug": "planned",
            "language": "de",
            "text_kind": "essay",
            "document": document("article", "Planned")
        }),
    )
    .await;
    let question = create_comment(&app, &grace, article, None, "A question").await;
    let answer = create_comment(&app, &ada, article, Some(question), "An answer").await;
    let deleted = create_comment(&app, &ada, article, None, "Deleted by the author").await;
    let comment = format!("/api/v1/comments/{deleted}");
    let deletion = app.write(Method::DELETE, &comment, &ada, Value::Null).await;
    assert!(deletion.status.is_success(), "{}", deletion.body);
    watch(&app, &ada, article).await;
    let read = json!({ "until": question });
    let marked = app
        .write(
            Method::POST,
            "/api/v1/account/notifications/read",
            &ada,
            read,
        )
        .await;
    assert!(marked.status.is_success(), "{}", marked.body);

    let export = export_account(&app, &ada).await;
    let consents = entries(&export, "licence_consents");
    assert_eq!(consents.len(), 2);
    assert_eq!(consents[0]["scope"], "profile");
    assert_eq!(consents[0]["article_id"], Value::Null);
    assert_eq!(consents[0]["revision_id"], Value::Null);
    assert_eq!(consents[1]["scope"], "article");
    assert_eq!(consents[1]["article_id"], article.to_string());
    assert_eq!(consents[1]["revision_id"], revision.to_string());
    assert_eq!(consents[1]["licence"], licence());
    assert_is_timestamp(&consents[1]["confirmed_at"]);

    let revisions = entries(&export, "revisions");
    assert_eq!(revisions.len(), 1);
    assert_eq!(revisions[0]["id"], revision.to_string());
    assert_eq!(revisions[0]["kind"], "created");
    assert_eq!(revisions[0]["parent_id"], Value::Null);
    assert_eq!(revisions[0]["article"]["id"], article.to_string());
    assert_eq!(revisions[0]["summary"], "Create article");
    assert_eq!(revisions[0]["licence"], licence());
    app.read(revisions[0]["path"].as_str().unwrap(), None)
        .await
        .expect(StatusCode::OK);

    assert_eq!(entries(&export, "drafts").len(), 2);
    let draft = entry_with_id(&export, "drafts", draft);
    assert_eq!(draft["kind"], "article");
    assert_eq!(draft["article_id"], article.to_string());
    assert_eq!(draft["base_revision_id"], revision.to_string());
    assert_eq!(draft["slug"], Value::Null);
    assert_eq!(draft["title"], "Unpublished");
    assert_eq!(draft["language"], "en");
    assert_eq!(draft["text_kind"], Value::Null);
    assert_eq!(draft["document"]["nodes"], draft_document["nodes"]);
    let new_draft = entry_with_id(&export, "drafts", new_draft);
    assert_eq!(new_draft["article_id"], Value::Null);
    assert_eq!(new_draft["base_revision_id"], Value::Null);
    assert_eq!(new_draft["slug"], "planned");
    assert_eq!(new_draft["title"], "Planned");
    assert_eq!(new_draft["language"], "de");
    assert_eq!(new_draft["text_kind"], "essay");

    assert_eq!(entries(&export, "comments").len(), 2);
    let answer = entry_with_id(&export, "comments", answer);
    assert_eq!(answer["article_id"], article.to_string());
    assert_eq!(answer["parent_id"], question.to_string());
    assert_eq!(answer["deleted"], Value::Null);
    assert_eq!(answer["body"], comment_body("An answer"));
    let deleted = entry_with_id(&export, "comments", deleted);
    assert_eq!(deleted["deleted"], "author");
    assert_eq!(deleted["body"], Value::Null);
    let watchlist = entries(&export, "watchlist");
    assert_eq!(watchlist.len(), 1);
    assert_eq!(watchlist[0]["article_id"], article.to_string());
    assert_is_timestamp(&watchlist[0]["watched_at"]);
    let asked_at: String = sqlx::query_scalar(
        "SELECT to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
         FROM article_comments WHERE id = $1",
    )
    .bind(question)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(export["notifications_read_until"], asked_at);
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_the_own_article_changes(pool: PgPool) {
    let (app, _register) = new_app(pool);
    let ada = app.sign_in("ada").await;
    let grace = app.sign_in("grace").await;
    for kind in [
        "change the language",
        "change the slug",
        "change the text kind",
        "unlink a translation",
    ] {
        for author in [&ada, &grace] {
            let change = app.prepare_change(author, kind).await;
            let applied = app.apply(author, &change).await;
            assert!(applied.status.is_success(), "{kind}: {}", applied.body);
        }
    }

    let export = export_account(&app, &ada).await;
    let changes = entries(&export, "article_changes");
    let kinds: HashSet<&str> = changes
        .iter()
        .map(|change| change["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        HashSet::from([
            "language_changed",
            "address_changed",
            "text_kind_changed",
            "translation_linked",
            "translation_unlinked",
        ])
    );

    let kinds = kinds.into_iter().collect::<Vec<_>>().join(",");
    let public = app
        .read(
            &format!("/api/v1/users/ada/contributions?limit=100&kind={kinds}"),
            None,
        )
        .await
        .expect(StatusCode::OK);
    let public = public.body["changes"].as_array().unwrap();
    assert_eq!(entry_ids(changes), entry_ids(public));
}

#[sqlx::test(migrations = "../migrations")]
async fn never_contains_secrets_or_data_of_others(pool: PgPool) {
    let (app, _register) = new_app(pool);
    let ada = app.sign_in("ada").await;
    let grace = app.sign_in("grace").await;
    app.hold(&grace, &["discussions.moderate"]).await;
    let article = app.create_article(&ada, "en").await;
    let foreign_article = app.create_article(&grace, "en").await;
    create_comment(&app, &grace, article, None, "Written by somebody else").await;
    let removed = create_comment(&app, &ada, article, None, "Removed by moderation").await;
    let removal = app
        .write(
            Method::POST,
            &format!("/api/v1/comments/{removed}/removal"),
            &grace,
            json!({ "erase": false }),
        )
        .await;
    assert!(removal.status.is_success(), "{}", removal.body);
    watch(&app, &grace, foreign_article).await;
    publish_profile(&app, &grace).await;
    let foreign_media = insert_media(&app, &grace, false).await;
    insert_media(&app, &ada, true).await;
    let foreign_draft = create_draft(
        &app,
        &grace,
        json!({ "kind": "article", "document": document("article", "Foreign draft") }),
    )
    .await;
    restrict(&app, &ada, &grace, true).await;
    restrict(&app, &ada, &grace, false).await;
    sqlx::query(
        "INSERT INTO identity_badges
             (id, identity_id, badge, origin, awarded_by, note, ended_at, end_reason,
              ended_by, end_note)
         VALUES (gen_random_uuid(), $1, 'staff', 'administrator', $2, 'Internal award note',
                 now(), 'revoked', $2, 'Internal revocation note')",
    )
    .bind(ada.user_id)
    .bind(grace.user_id)
    .execute(&app.pool)
    .await
    .unwrap();

    let invitation = redeem_invitation(&app, &ada, &grace).await;
    let own_invitation = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO instance_invitations (id, code_hash, kind, note, created_by)
         VALUES ($1, sha256('unused'), 'transferable', 'Internal own invitation', $2)",
    )
    .bind(own_invitation)
    .bind(ada.user_id)
    .execute(&app.pool)
    .await
    .unwrap();

    let mut secrets: Vec<String> = sqlx::query_scalar(
        "SELECT password_hash FROM password_credentials
         UNION ALL SELECT encode(token_hash, 'hex') FROM sessions
         UNION ALL SELECT id::text FROM sessions
         UNION ALL SELECT encode(recipient_hash, 'hex') FROM email_verification_deliveries
         UNION ALL SELECT encode(sha256, 'hex') FROM media_blobs
         UNION ALL SELECT generation::text FROM media_blobs
         UNION ALL SELECT id::text FROM audit_log_entries
         UNION ALL SELECT encode(code_hash, 'hex') FROM instance_invitations",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert!(secrets.len() > 10, "{}", secrets.len());
    secrets.push(ada.cookie.split_once('=').unwrap().1.to_owned());
    secrets.extend(
        [
            grace.id(),
            foreign_article,
            foreign_media,
            foreign_draft,
            invitation,
            own_invitation,
        ]
        .map(|id| id.to_string()),
    );
    secrets.extend(
        [
            "Internal",
            "Removed",
            "removal_reason",
            "somebody else",
            "bound@example.net",
            "Bound@example.net",
            "transferable",
            "Foreign draft",
            "grace",
        ]
        .map(str::to_owned),
    );

    let export = export_account(&app, &ada).await;
    let text = export.to_string();
    for secret in secrets {
        assert!(!text.contains(&secret), "the export contains {secret}");
    }
    let removed = entry_with_id(&export, "comments", removed);
    assert_eq!(removed["deleted"], "moderator");
    assert_eq!(removed["body"], Value::Null);
    assert_eq!(entries(&export, "restrictions").len(), 2);
    assert_eq!(entries(&export, "badges").len(), 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn never_contains_redacted_content(pool: PgPool) {
    let (app, _register) = new_app(pool);
    let ada = app.sign_in("ada").await;
    let root = app.sign_in("root_account").await;
    grant_administrator(&app.pool, "root_account")
        .await
        .unwrap();
    let (article, first) =
        publish_article(&app, &ada, SECRET, article_document(SECRET, PARAGRAPH)).await;
    let published = app
        .write(
            Method::POST,
            &format!("/api/v1/articles/{article}/revisions"),
            &ada,
            json!({
                "base_revision_id": first,
                "document": article_document("Corrected.", PARAGRAPH),
                "licence": licence()
            }),
        )
        .await
        .expect(StatusCode::CREATED);
    let draft = create_draft(
        &app,
        &ada,
        json!({
            "kind": "article",
            "article_id": article,
            "base_revision_id": published.body["revision"]["id"],
            "document": article_document(SECRET, PARAGRAPH)
        }),
    )
    .await;
    let before = export_account(&app, &ada).await;
    assert_eq!(before.to_string().matches(SECRET).count(), 2);

    let targets = json!({
        "revisions": [first],
        "elements": [PARAGRAPH],
        "summaries": [first]
    });
    redact(&app, &root, article, targets).await;
    let redacted = export_account(&app, &ada).await;
    assert!(!redacted.to_string().contains(SECRET));
    let revision = entry_with_id(&redacted, "revisions", first);
    assert_eq!(revision["summary"], "");
    assert_eq!(revision["summary_redacted"], true);
    assert!(entry_with_id(&redacted, "drafts", draft)["document"].is_object());

    replace_draft_document(&app, draft, article_document(SECRET, PARAGRAPH)).await;
    let stale = export_account(&app, &ada).await;
    assert!(!stale.to_string().contains(SECRET));
    let stale = entry_with_id(&stale, "drafts", draft);
    assert_eq!(stale["document"], Value::Null);
    assert_eq!(stale["title"], Value::Null);

    replace_draft_document(&app, draft, article_document("Fine.", FRESH_PARAGRAPH)).await;
    let healed = export_account(&app, &ada).await;
    assert!(entry_with_id(&healed, "drafts", draft)["document"].is_object());
}

async fn insert_redaction(app: &TestApp, subject_type: &str, subject: Uuid, affected: Value) {
    insert_redaction_of(app, subject_type, subject, json!({}), affected).await;
}

async fn insert_redaction_of(
    app: &TestApp,
    subject_type: &str,
    subject: Uuid,
    targets: Value,
    affected: Value,
) {
    sqlx::query(
        "INSERT INTO redactions
             (id, actor_id, category, case_reference, subject_type, subject_id, targets, affected)
         VALUES (gen_random_uuid(), gen_random_uuid(), 'privacy', 'T-2027-004', $1, $2, $3, $4)",
    )
    .bind(subject_type)
    .bind(subject)
    .bind(targets)
    .bind(affected)
    .execute(&app.pool)
    .await
    .unwrap();
}

async fn create_article_draft(
    app: &TestApp,
    owner: &Session,
    article: Uuid,
    revision: Uuid,
) -> Uuid {
    create_draft(
        app,
        owner,
        json!({
            "kind": "article",
            "article_id": article,
            "base_revision_id": revision,
            "document": article_document("Fresh.", FRESH_PARAGRAPH)
        }),
    )
    .await
}

fn assert_withheld(export: &Value, draft: Uuid) {
    let draft = entry_with_id(export, "drafts", draft);
    for field in ["title", "slug", "document"] {
        assert_eq!(draft[field], Value::Null, "{field}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn withholds_profile_documents_and_drafts_with_an_unresolved_redaction(pool: PgPool) {
    let (app, _register) = new_app(pool);
    let ada = app.sign_in("ada").await;
    publish_profile(&app, &ada).await;
    let (revision, publication): (Uuid, String) = sqlx::query_as(
        "SELECT revision_id,
                to_char(published_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')
         FROM profile_documents WHERE identity_id = $1",
    )
    .bind(ada.user_id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let draft = create_draft(
        &app,
        &ada,
        json!({
            "kind": "profile",
            "base_revision_id": revision,
            "document": document("profile", SECRET)
        }),
    )
    .await;
    let resolved = export_account(&app, &ada).await;
    assert!(resolved["profile_document"]["document"].is_object());
    let exported = entry_with_id(&resolved, "drafts", draft);
    assert_eq!(exported["base_revision_id"], revision.to_string());
    assert_eq!(exported["title"], SECRET);

    let affected = json!({ "document_unresolved": true, "unresolved_publication": publication });
    insert_redaction(&app, "profile", ada.id(), affected).await;
    let unresolved = export_account(&app, &ada).await;
    let mut expected = resolved["profile_document"].clone();
    expected["document"] = Value::Null;
    assert_eq!(unresolved["profile_document"], expected);
    assert_withheld(&unresolved, draft);

    sqlx::query("UPDATE profile_documents SET published_at = now() WHERE identity_id = $1")
        .bind(ada.user_id)
        .execute(&app.pool)
        .await
        .unwrap();
    let republished = export_account(&app, &ada).await;
    assert!(republished["profile_document"]["document"].is_object());
    assert_withheld(&republished, draft);

    let path = format!("/api/v1/drafts/{draft}?version=1");
    let deleted = app.write(Method::DELETE, &path, &ada, Value::Null).await;
    assert!(deleted.status.is_success(), "{}", deleted.body);
    let later = create_draft(
        &app,
        &ada,
        json!({
            "kind": "profile",
            "base_revision_id": revision,
            "document": document("profile", "Later")
        }),
    )
    .await;
    let export = export_account(&app, &ada).await;
    assert_eq!(entry_with_id(&export, "drafts", later)["title"], "Later");
}

#[sqlx::test(migrations = "../migrations")]
async fn withholds_drafts_that_hold_an_earlier_identifier_of_redacted_content(pool: PgPool) {
    let (app, _register) = new_app(pool);
    let ada = app.sign_in("ada").await;
    let (article, revision) =
        publish_article(&app, &ada, "", article_document("Text.", PARAGRAPH)).await;
    let draft = create_draft(
        &app,
        &ada,
        json!({
            "kind": "article",
            "article_id": article,
            "base_revision_id": revision,
            "document": article_document(SECRET, PARAGRAPH)
        }),
    )
    .await;

    let unrelated = json!({ "related_identifiers": [FRESH_PARAGRAPH], "unresolved_revisions": 0 });
    insert_redaction(&app, "article", article, unrelated).await;
    let export = export_account(&app, &ada).await;
    assert!(export.to_string().contains(SECRET));

    let related = json!({ "related_identifiers": [PARAGRAPH], "unresolved_revisions": 0 });
    insert_redaction(&app, "article", article, related).await;
    let export = export_account(&app, &ada).await;
    assert!(!export.to_string().contains(SECRET));
    assert_withheld(&export, draft);

    let bob = app.sign_in("bob").await;
    let later = create_article_draft(&app, &bob, article, revision).await;
    let export = export_account(&app, &bob).await;
    assert!(entry_with_id(&export, "drafts", later)["document"].is_object());
}

async fn insert_cleared_field(app: &TestApp, article: Uuid, element: Uuid, field: &str) -> i64 {
    let (redaction, generation): (Uuid, i64) = sqlx::query_as(
        "INSERT INTO redactions
             (id, actor_id, category, case_reference, subject_type, subject_id, targets, affected)
         VALUES (gen_random_uuid(), gen_random_uuid(), 'privacy', 'T-2027-005', 'article', $1,
                 '{}', '{\"unresolved_revisions\": 0}')
         RETURNING id, (extract(epoch FROM created_at) * 1000000)::bigint",
    )
    .bind(article)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO redaction_cleared_fields (subject_id, element_id, field, redaction_id)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(article)
    .bind(element)
    .bind(field)
    .bind(redaction)
    .execute(&app.pool)
    .await
    .unwrap();
    generation
}

async fn set_draft_generation(app: &TestApp, draft: Uuid, generation: i64) {
    sqlx::query("UPDATE document_drafts SET redaction_generation = $2 WHERE id = $1")
        .bind(draft)
        .bind(generation)
        .execute(&app.pool)
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn withholds_drafts_that_hold_cleared_names_or_descriptions(pool: PgPool) {
    let (app, _register) = new_app(pool);
    let ada = app.sign_in("ada").await;
    let (article, revision) =
        publish_article(&app, &ada, "", article_document("Text.", PARAGRAPH)).await;
    let draft = create_article_draft(&app, &ada, article, revision).await;
    let mut named = article_document("Fresh.", FRESH_PARAGRAPH);
    named["nodes"][INTRO]["name"] = json!(SECRET);
    replace_draft_document(&app, draft, named).await;

    let intro = Uuid::parse_str(INTRO).unwrap();
    let heading = Uuid::parse_str(HEADING).unwrap();
    let generation = insert_cleared_field(&app, article, intro, "name").await;
    assert_withheld(&export_account(&app, &ada).await, draft);
    set_draft_generation(&app, draft, generation - 1).await;
    assert_withheld(&export_account(&app, &ada).await, draft);
    set_draft_generation(&app, draft, generation).await;
    let known = export_account(&app, &ada).await;
    assert!(entry_with_id(&known, "drafts", draft)["document"].is_object());

    insert_cleared_field(&app, article, heading, "name").await;
    let generation = insert_cleared_field(&app, article, heading, "description").await;
    let unrelated = export_account(&app, &ada).await;
    assert!(entry_with_id(&unrelated, "drafts", draft)["document"].is_object());

    let (app, _second_register) = new_app(app.pool.clone());
    let wildcard = insert_cleared_field(&app, article, Uuid::nil(), "name").await;
    assert!(wildcard > generation);
    assert_withheld(&export_account(&app, &ada).await, draft);
    set_draft_generation(&app, draft, wildcard).await;
    let known = export_account(&app, &ada).await;
    assert!(entry_with_id(&known, "drafts", draft)["document"].is_object());

    let connector = Uuid::parse_str(FRESH_CONNECTOR).unwrap();
    let mut connected = article_document("Fresh.", FRESH_PARAGRAPH);
    connected["nodes"][ROOT]["children"] = json!([HEADING, INTRO, FRESH_CONNECTOR]);
    connected["nodes"][FRESH_CONNECTOR] = json!({
        "type": "connector",
        "from": { "node": HEADING },
        "to": { "node": INTRO },
        "description": SECRET
    });
    replace_draft_document(&app, draft, connected).await;
    let described = insert_cleared_field(&app, article, connector, "description").await;
    sqlx::query("UPDATE document_drafts SET updated_at = clock_timestamp() WHERE id = $1")
        .bind(draft)
        .execute(&app.pool)
        .await
        .unwrap();
    assert_withheld(&export_account(&app, &ada).await, draft);
    set_draft_generation(&app, draft, described).await;
    let known = export_account(&app, &ada).await;
    assert!(entry_with_id(&known, "drafts", draft)["document"].is_object());
}

#[sqlx::test(migrations = "../migrations")]
async fn withholds_all_drafts_of_an_article_with_an_unresolved_revision(pool: PgPool) {
    let (app, _register) = new_app(pool);
    let ada = app.sign_in("ada").await;
    let (article, revision) =
        publish_article(&app, &ada, "", article_document("Text.", PARAGRAPH)).await;
    let edit = create_draft(
        &app,
        &ada,
        json!({
            "kind": "article",
            "article_id": article,
            "base_revision_id": revision,
            "document": article_document(SECRET, FRESH_PARAGRAPH)
        }),
    )
    .await;
    let translation = create_draft(
        &app,
        &ada,
        json!({
            "kind": "article",
            "translation_source_revision_id": revision,
            "language": "de",
            "slug": "translated",
            "document": article_document(SECRET, FRESH_PARAGRAPH)
        }),
    )
    .await;
    let other = create_draft(
        &app,
        &ada,
        json!({ "kind": "article", "document": document("article", "Other") }),
    )
    .await;
    let export = export_account(&app, &ada).await;
    assert_eq!(export.to_string().matches(SECRET).count(), 2);
    assert_eq!(
        entry_with_id(&export, "drafts", translation)["slug"],
        "translated"
    );

    let affected = json!({ "related_identifiers": [], "unresolved_revisions": 1 });
    insert_redaction(&app, "article", article, affected).await;
    let export = export_account(&app, &ada).await;
    assert!(!export.to_string().contains(SECRET));
    assert_withheld(&export, edit);
    assert_withheld(&export, translation);
    assert_eq!(entry_with_id(&export, "drafts", other)["title"], "Other");

    let bob = app.sign_in("bob").await;
    let later = create_article_draft(&app, &bob, article, revision).await;
    let export = export_account(&app, &bob).await;
    assert!(entry_with_id(&export, "drafts", later)["document"].is_object());
}

#[sqlx::test(migrations = "../migrations")]
async fn describes_revisions_like_the_change_feed(pool: PgPool) {
    let (app, _register) = new_app(pool);
    let ada = app.sign_in("ada").await;
    for kind in ["publish", "restore", "revert"] {
        let change = app.prepare_change(&ada, kind).await;
        app.apply(&ada, &change).await.expect(StatusCode::CREATED);
    }

    let export = export_account(&app, &ada).await;
    let exported: HashSet<String> = entries(&export, "revisions")
        .iter()
        .map(|revision| json!([revision["id"], revision["kind"], revision["parent_id"]]))
        .map(|revision| revision.to_string())
        .collect();
    let public = app
        .read("/api/v1/users/ada/contributions?limit=100", None)
        .await
        .expect(StatusCode::OK);
    let public: HashSet<String> = public.body["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|change| {
            json!([
                change["id"],
                change["kind"],
                change["revision"]["parent_id"]
            ])
        })
        .map(|change| change.to_string())
        .collect();
    assert_eq!(exported, public);
    for kind in ["created", "edited", "restored", "reverted"] {
        assert!(exported.iter().any(|revision| revision.contains(kind)));
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn contains_complete_lists_in_a_stable_order(pool: PgPool) {
    let (app, _register) = new_app(pool);
    let ada = app.sign_in("ada").await;
    let (article, revision) = publish_article(
        &app,
        &ada,
        "Create article",
        article_document("Text.", PARAGRAPH),
    )
    .await;
    insert_many_rows(&app, &ada, article, revision).await;

    let export = export_account(&app, &ada).await;
    let rows = usize::try_from(MANY_ROWS).unwrap();
    for (section, expected) in [
        ("roles", rows),
        ("badges", rows),
        ("sessions", rows + 1),
        ("licence_consents", rows * 2 + 1),
        ("restrictions", rows),
        ("media", rows),
        ("revisions", rows + 1),
        ("article_changes", rows),
        ("drafts", rows),
        ("comments", rows),
        ("watchlist", rows),
    ] {
        let entries = entries(&export, section);
        let distinct: HashSet<String> = entries.iter().map(Value::to_string).collect();
        assert_eq!(entries.len(), expected, "{section}");
        assert_eq!(distinct.len(), expected, "{section}");
    }

    for (section, key) in [
        ("roles", "id"),
        ("media", "id"),
        ("article_changes", "id"),
        ("drafts", "id"),
        ("comments", "id"),
        ("watchlist", "article_id"),
    ] {
        let ids = entries(&export, section)
            .iter()
            .map(|entry| entry[key].as_str().unwrap());
        assert!(
            ids.is_sorted_by(|first, second| first > second),
            "{section}"
        );
    }
    let repeated = export_account(&app, &ada).await;
    let repeatable = SECTIONS
        .into_iter()
        .filter(|section| *section != "exported_at");
    for section in repeatable {
        assert_eq!(repeated[section], export[section], "{section}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn is_available_to_restricted_accounts_but_not_to_visitors(pool: PgPool) {
    let (app, _register) = new_app(pool);
    let ada = app.sign_in("ada").await;
    let grace = app.sign_in("grace").await;
    restrict(&app, &ada, &grace, false).await;

    let export = export_account(&app, &ada).await;
    let restrictions = entries(&export, "restrictions");
    assert_eq!(restrictions.len(), 1);
    assert_eq!(restrictions[0]["ended_at"], Value::Null);
    assert_eq!(export["profile_document"], Value::Null);
    assert_eq!(export["notifications_read_until"], Value::Null);
    assert_eq!(export["admission"], Value::Null);
    assert_eq!(export["invitation"], Value::Null);
    for section in ["media", "revisions", "drafts", "comments", "watchlist"] {
        assert_eq!(export[section], json!([]), "{section}");
    }

    app.read(EXPORT, None)
        .await
        .expect_error(StatusCode::UNAUTHORIZED, "unauthenticated");
}

#[sqlx::test(migrations = "../migrations")]
async fn limits_the_exports_of_an_account_per_hour(pool: PgPool) {
    let (app, _register) = new_app(pool);
    let ada = app.sign_in("ada").await;
    let grace = app.sign_in("grace").await;
    for _ in 0..EXPORTS_PER_HOUR {
        export_account(&app, &ada).await;
    }

    let limited = app
        .read(EXPORT, Some(&ada))
        .await
        .expect_error(StatusCode::TOO_MANY_REQUESTS, "rate_limited");
    assert!(limited.headers.contains_key(RETRY_AFTER));
    export_account(&app, &grace).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn bounds_running_exports_and_releases_them_after_a_disconnect(pool: PgPool) {
    let (app, _register) = new_app(pool);
    let visitor = app.sign_in("visitor").await;
    let article = app.create_article(&visitor, "en").await;
    let mut accounts = Vec::new();
    let mut stalled = Vec::new();
    for number in 0..RUNNING_EXPORTS {
        let account = app.sign_in(&format!("account_{number}")).await;
        insert_long_comments(&app, &account, article).await;
        let response = start_export(&app, &account).await;
        assert_eq!(response.status(), StatusCode::OK);
        accounts.push(account);
        stalled.push(response);
    }

    for account in [&visitor, &accounts[0]] {
        let busy = app
            .read(EXPORT, Some(account))
            .await
            .expect_error(StatusCode::SERVICE_UNAVAILABLE, "service_busy");
        assert!(busy.headers.contains_key(RETRY_AFTER));
    }
    wait_until_connections_are_idle(&app.pool).await;

    drop(stalled.pop());
    wait_for_free_export(&app, &visitor)
        .await
        .expect(StatusCode::OK);
    let resumed = stalled.pop().unwrap().into_body();
    let resumed = resumed.collect().await.unwrap().to_bytes();
    let resumed: Value = serde_json::from_slice(&resumed).unwrap();
    assert_eq!(
        entries(&resumed, "comments").len(),
        usize::try_from(MANY_ROWS).unwrap()
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn aborts_the_response_when_a_section_cannot_be_read(pool: PgPool) {
    let (app, _register) = new_app(pool);
    let ada = app.sign_in("ada").await;
    let article = app.create_article(&ada, "en").await;
    insert_long_comments(&app, &ada, article).await;
    sqlx::query("ALTER TABLE article_watches RENAME TO unavailable_watches")
        .execute(&app.pool)
        .await
        .unwrap();

    let response = start_export(&app, &ada).await;
    assert_eq!(response.status(), StatusCode::OK);
    let mut body = response.into_body();
    let mut received = Vec::new();
    let error = loop {
        match body.frame().await {
            Some(Ok(frame)) => received.extend_from_slice(&frame.into_data().unwrap()),
            Some(Err(error)) => break error,
            None => panic!("the incomplete export ended like a complete one"),
        }
    };
    assert_eq!(error.to_string(), "the export was interrupted");
    assert!(!received.is_empty());
    assert!(serde_json::from_slice::<Value>(&received).is_err());

    sqlx::query("ALTER TABLE unavailable_watches RENAME TO article_watches")
        .execute(&app.pool)
        .await
        .unwrap();
    wait_for_free_export(&app, &ada)
        .await
        .expect(StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn withholds_drafts_of_an_article_whose_elements_were_all_removed(pool: PgPool) {
    let (app, _register) = new_app(pool);
    let ada = app.sign_in("ada").await;
    let (article, revision) =
        publish_article(&app, &ada, "", article_document("Text.", PARAGRAPH)).await;
    let draft = create_draft(
        &app,
        &ada,
        json!({
            "kind": "article",
            "article_id": article,
            "base_revision_id": revision,
            "document": article_document(SECRET, FRESH_PARAGRAPH)
        }),
    )
    .await;

    let affected = json!({ "related_identifiers": [], "unresolved_revisions": 0 });
    let targets = json!({ "elements": "all" });
    insert_redaction_of(&app, "article", article, targets, affected).await;
    let export = export_account(&app, &ada).await;
    assert!(!export.to_string().contains(SECRET));
    assert_withheld(&export, draft);

    let bob = app.sign_in("bob").await;
    let later = create_article_draft(&app, &bob, article, revision).await;
    let export = export_account(&app, &bob).await;
    assert!(entry_with_id(&export, "drafts", later)["document"].is_object());
}

#[sqlx::test(migrations = "../migrations")]
async fn withholds_drafts_with_connectors_until_they_are_saved_after_a_redaction(pool: PgPool) {
    const SHAPE: &str = "00000000-0000-7000-8000-0000000000d3";
    const CONNECTOR: &str = "00000000-0000-7000-8000-0000000000d4";
    let (app, _register) = new_app(pool);
    let ada = app.sign_in("ada").await;
    let (article, revision) =
        publish_article(&app, &ada, "", article_document("Text.", PARAGRAPH)).await;
    let mut document = article_document("Text.", FRESH_PARAGRAPH);
    document["nodes"][ROOT]["children"] = json!([HEADING, INTRO, SHAPE, CONNECTOR]);
    document["nodes"][SHAPE] = json!({ "type": "shape", "shape": "rectangle", "fill": "#336699" });
    document["nodes"][CONNECTOR] = json!({
        "type": "connector",
        "from": { "node": INTRO },
        "to": { "node": SHAPE },
        "stroke": { "color": "#112233", "width": 2 },
        "alt": SECRET
    });
    let draft = create_draft(
        &app,
        &ada,
        json!({
            "kind": "article",
            "article_id": article,
            "base_revision_id": revision,
            "document": document.clone()
        }),
    )
    .await;

    let affected = json!({ "related_identifiers": [], "unresolved_revisions": 0 });
    insert_redaction(&app, "article", article, affected).await;
    let export = export_account(&app, &ada).await;
    assert!(!export.to_string().contains(SECRET));
    assert_withheld(&export, draft);

    app.write(
        Method::PUT,
        &format!("/api/v1/drafts/{draft}"),
        &ada,
        json!({ "version": 1, "document": document }),
    )
    .await
    .expect(StatusCode::OK);
    let saved = export_account(&app, &ada).await;
    assert!(entry_with_id(&saved, "drafts", draft)["document"].is_object());
}

#[sqlx::test(migrations = "../migrations")]
async fn exports_the_licence_consents_of_owned_bots(pool: PgPool) {
    let (app, _register) = new_app(pool);
    let ada = app.sign_in("ada").await;
    let grace = app.sign_in("grace").await;
    let (article, revision) = publish_article(
        &app,
        &ada,
        "Create article",
        article_document("Text.", PARAGRAPH),
    )
    .await;
    let bot = Uuid::now_v7();
    sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, 'bot', 'typobot')")
        .bind(bot)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO bots (id, owner_id, description, rules_version) VALUES ($1, $2, 'Fixes typos', '1')")
        .bind(bot)
        .bind(ada.id())
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO article_licence_consents
             (id, account_id, article_id, licence_key, terms_version, revision_id)
         VALUES (gen_random_uuid(), $1, $2, 'CC-BY-SA-4.0', '1', $3)",
    )
    .bind(bot)
    .bind(article)
    .bind(revision)
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO profile_licence_consents (id, account_id, licence_key, terms_version)
         VALUES (gen_random_uuid(), $1, 'CC-BY-SA-4.0', 'terms-1')",
    )
    .bind(bot)
    .execute(&app.pool)
    .await
    .unwrap();

    let export = export_account(&app, &ada).await;
    let consents = entries(&export, "bot_licence_consents");
    assert_eq!(consents.len(), 2);
    assert_eq!(consents[0]["scope"], "profile");
    assert_eq!(consents[1]["scope"], "article");
    assert_eq!(consents[1]["article_id"], article.to_string());
    assert_eq!(consents[1]["revision_id"], revision.to_string());
    assert_eq!(consents[1]["licence"], licence());
    for consent in consents {
        assert_eq!(consent["bot_id"], bot.to_string());
        assert_eq!(consent["bot_username"], "typobot");
        assert_is_timestamp(&consent["confirmed_at"]);
    }
    assert_eq!(entries(&export, "licence_consents").len(), 1);
    sqlx::query(
        "INSERT INTO bot_capability_requests
             (id, bot_id, capability, reason, requested_by, decided_at, decided_by, decision,
              decision_note)
         VALUES (gen_random_uuid(), $1, 'articles.edit', 'Fixes typos.', $2, now(),
                 gen_random_uuid(), 'declined', 'Describe the edits first.')",
    )
    .bind(bot)
    .bind(ada.id())
    .execute(&app.pool)
    .await
    .unwrap();
    let export = export_account(&app, &ada).await;
    let requests = entries(&export, "bot_capability_requests");
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0]["bot_id"], bot.to_string());
    assert_eq!(requests[0]["reason"], "Fixes typos.");
    assert_eq!(requests[0]["decision"], "declined");
    assert_eq!(requests[0]["decision_note"], "Describe the edits first.");
    assert!(requests[0].get("decided_by").is_none());
    sqlx::query(
        "INSERT INTO bot_capability_grants
             (id, bot_id, capability, granted_by, note, ended_at, ended_by, end_note)
         VALUES (gen_random_uuid(), $1, 'articles.edit', gen_random_uuid(), 'Looks careful.',
                 now(), gen_random_uuid(), 'Edits lacked summaries.')",
    )
    .bind(bot)
    .execute(&app.pool)
    .await
    .unwrap();
    let export = export_account(&app, &ada).await;
    let grants = entries(&export, "bot_capability_grants");
    assert_eq!(grants.len(), 1);
    assert_eq!(grants[0]["bot_id"], bot.to_string());
    assert_eq!(grants[0]["capability"], "articles.edit");
    assert_eq!(grants[0]["note"], "Looks careful.");
    assert_eq!(grants[0]["end_note"], "Edits lacked summaries.");
    assert_is_timestamp(&grants[0]["granted_at"]);
    assert_is_timestamp(&grants[0]["ended_at"]);
    assert!(grants[0].get("granted_by").is_none());
    assert!(grants[0].get("ended_by").is_none());

    let other = export_account(&app, &grace).await;
    assert!(entries(&other, "bot_licence_consents").is_empty());
    assert!(entries(&other, "bot_capability_requests").is_empty());
    assert!(entries(&other, "bot_capability_grants").is_empty());
}
