// SPDX-License-Identifier: AGPL-3.0-only

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    CASE, HEADING, INTRO, PARAGRAPH, ROOT, SECRET, Session, TestApp, document, profile_document,
    profile_fixture, profile_request, request,
};

const SECTION: &str = "00000000-0000-7000-8000-0000000000f1";
const SECTION_HEADING: &str = "00000000-0000-7000-8000-0000000000f2";
const OWN_BLOCK: &str = "00000000-0000-7000-8000-0000000000f3";
const OWN_TEXT: &str = "Own text of the draft.";
const LAYER_SECRET: &str = "Layer about the private person";
const SECTION_SECRET: &str = "Chapter on the private person";
const GROUP: &str = "00000000-0000-7000-8000-0000000000f4";
const OWN_NODE: &str = "00000000-0000-7000-8000-0000000000f5";

fn named(body: &str, layer: &str, section: &str) -> Value {
    let mut named = document("Rhemon", body);
    let nodes = &mut named["nodes"];
    nodes[ROOT]["children"] = json!([HEADING, SECTION]);
    nodes[INTRO]["name"] = json!(layer);
    nodes[SECTION] = json!({
        "type": "section",
        "name": section,
        "children": [SECTION_HEADING, INTRO]
    });
    nodes[SECTION_HEADING] =
        json!({ "type": "heading", "content": [{ "type": "text", "text": "History" }] });
    named
}

fn own_draft() -> Value {
    let mut draft = named(SECRET, LAYER_SECRET, SECTION_SECRET);
    draft["nodes"][INTRO]["blocks"] = json!([{
        "type": "paragraph",
        "id": OWN_BLOCK,
        "content": [{ "type": "text", "text": OWN_TEXT }]
    }]);
    draft
}

fn grouped(mut document: Value, layer: &str) -> Value {
    document["nodes"][ROOT]["children"] = json!([HEADING, GROUP]);
    document["nodes"][GROUP] = json!({ "type": "group", "name": layer, "children": [INTRO] });
    document
}

fn draft_without_target(mut document: Value) -> Value {
    let nodes = document["nodes"].as_object_mut().unwrap();
    nodes.remove(INTRO);
    nodes[GROUP]["children"] = json!([OWN_NODE]);
    nodes.insert(
        OWN_NODE.to_owned(),
        json!({
            "type": "text",
            "blocks": [{
                "type": "paragraph",
                "id": OWN_BLOCK,
                "content": [{ "type": "text", "text": OWN_TEXT }]
            }]
        }),
    );
    document
}

fn assert_group_unnamed(draft: &Value) {
    assert!(draft.to_string().contains(OWN_TEXT), "{draft}");
    assert_eq!(draft["nodes"][GROUP]["type"], "group");
    assert!(!draft.to_string().contains(LAYER_SECRET), "{draft}");
}

fn assert_names_cleared(document: &Value) {
    let serialized = document.to_string();
    assert!(!serialized.contains(LAYER_SECRET), "{document}");
    assert!(!serialized.contains(SECTION_SECRET), "{document}");
}

#[sqlx::test(migrations = "../migrations")]
async fn replays_the_removal_of_recorded_names(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_names").await;
    let created = app
        .send(
            Method::POST,
            "/api/v1/articles",
            Some(&admin),
            Some(&json!({
                "slug": "names",
                "language": "en",
                "summary": "Create article",
                "document": named(SECRET, LAYER_SECRET, SECTION_SECRET)
            })),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let article = created.body["id"].as_str().unwrap().to_owned();
    let first = created.body["revision"]["id"].as_str().unwrap().to_owned();
    let published = app
        .publish(
            &admin,
            &article,
            &first,
            named("Corrected.", "Neutral layer", "Neutral chapter"),
        )
        .await;
    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
    let head = published.body["revision"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let draft = app
        .create_draft(
            &admin,
            &json!({
                "kind": "article",
                "article_id": article,
                "base_revision_id": head,
                "document": own_draft()
            }),
        )
        .await;
    app.initialize_register("admin_names").await;
    app.snapshot().await;

    let targets = json!({ "revisions": [first], "elements": [PARAGRAPH] });
    let executed = app
        .execute(&admin, &request(Uuid::now_v7(), &article, &targets))
        .await;

    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    assert_eq!(executed.body["affected"]["drafts"], 1);
    let redacted = app.stored_document(&first).await;
    assert_names_cleared(&redacted);
    let rewritten = app.read_draft(&admin, &draft).await["document"].clone();
    assert_names_cleared(&rewritten);
    assert!(rewritten.to_string().contains(OWN_TEXT));

    app.restore(true).await;
    assert!(app.only_draft().await.contains(LAYER_SECRET));
    assert!(
        app.stored_document(&first)
            .await
            .to_string()
            .contains(SECTION_SECRET)
    );
    let report = app.replay("admin_names").await;

    assert_eq!(report.entries[0].drafts, 1, "{report}");
    assert_eq!(app.stored_document(&first).await, redacted);
    assert_eq!(app.read_draft(&admin, &draft).await["document"], rewritten);
}

impl TestApp {
    async fn make_draft_unreadable(&self, draft: &str) {
        sqlx::query(
            "UPDATE document_drafts SET document = jsonb_set(document, '{schema}', '999')
             WHERE id = $1::uuid",
        )
        .bind(draft)
        .execute(&self.pool)
        .await
        .unwrap();
    }

    async fn stored_draft(&self, draft: &str) -> String {
        sqlx::query_scalar("SELECT document::text FROM document_drafts WHERE id = $1::uuid")
            .bind(draft)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn stored_draft_without_group_name(&self, draft: &str) -> String {
        sqlx::query_scalar(
            "SELECT (document #- $2::text[])::text FROM document_drafts WHERE id = $1::uuid",
        )
        .bind(draft)
        .bind(["nodes", GROUP, "name"])
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }
}

enum RestoredDamage {
    Unreadable,
    TargetRemoved,
}

async fn replay_after_damaged_restore(app: &TestApp, damage: RestoredDamage) -> (Session, String) {
    let admin = app.sign_in_administrator("admin_unread_names").await;
    let writer = app.sign_in("writer").await;
    let copier = app.sign_in("copier").await;
    let created = app
        .send(
            Method::POST,
            "/api/v1/articles",
            Some(&admin),
            Some(&json!({
                "slug": "unread-names",
                "language": "en",
                "summary": "Create article",
                "document": grouped(document("Rhemon", SECRET), LAYER_SECRET)
            })),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let article = created.body["id"].as_str().unwrap().to_owned();
    let first = created.body["revision"]["id"].as_str().unwrap().to_owned();
    let corrected = grouped(document("Rhemon", "Corrected."), "Neutral layer");
    let published = app.publish(&admin, &article, &first, corrected).await;
    assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
    let head = published.body["revision"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut draft_body = json!({
        "kind": "article",
        "article_id": article,
        "base_revision_id": head,
        "document": grouped(document("Rhemon", SECRET), LAYER_SECRET)
    });
    let copied_draft = app.create_draft(&copier, &draft_body).await;
    draft_body["document"] = draft_without_target(draft_body["document"].take());
    let draft = app.create_draft(&admin, &draft_body).await;
    let unreadable_draft = app.create_draft(&writer, &draft_body).await;
    app.initialize_register("admin_unread_names").await;
    app.snapshot().await;
    let targets = json!({ "revisions": [first], "elements": [PARAGRAPH] });
    let executed = app
        .execute(&admin, &request(Uuid::now_v7(), &article, &targets))
        .await;
    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    assert_eq!(executed.body["affected"]["drafts"], 3);
    assert_group_unnamed(&app.read_draft(&admin, &draft).await["document"]);

    app.restore(true).await;
    match damage {
        RestoredDamage::Unreadable => app.make_unreadable("Create article").await,
        RestoredDamage::TargetRemoved => {
            app.without_triggers(&format!(
                "UPDATE article_revisions
                 SET document = replace(document::text, '{PARAGRAPH}', '{OWN_BLOCK}')::jsonb
                 WHERE id = '{first}'"
            ))
            .await;
        }
    }
    app.make_draft_unreadable(&unreadable_draft).await;
    app.make_draft_unreadable(&copied_draft).await;
    assert!(app.stored_draft(&draft).await.contains(LAYER_SECRET));
    assert!(
        app.stored_draft(&unreadable_draft)
            .await
            .contains(LAYER_SECRET)
    );
    let unnamed = app.stored_draft_without_group_name(&unreadable_draft).await;
    let report = app.replay("admin_unread_names").await;

    assert_eq!(report.entries[0].fallbacks, 1, "{report}");
    assert_eq!(report.entries[0].drafts, 3, "{report}");
    assert_group_unnamed(&app.read_draft(&admin, &draft).await["document"]);
    assert_eq!(app.stored_draft(&unreadable_draft).await, unnamed);
    let replaced = app.stored_draft(&copied_draft).await;
    assert!(!replaced.contains(LAYER_SECRET), "{replaced}");
    assert!(!replaced.contains(SECRET), "{replaced}");
    assert!(!replaced.contains("999"), "{replaced}");
    (admin, article)
}

#[sqlx::test(migrations = "../migrations")]
async fn clears_every_draft_name_when_the_restored_revision_is_unreadable(pool: PgPool) {
    let app = TestApp::new(pool);
    replay_after_damaged_restore(&app, RestoredDamage::Unreadable).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn clears_every_draft_name_when_the_restored_revision_lacks_the_target(pool: PgPool) {
    let app = TestApp::new(pool);
    replay_after_damaged_restore(&app, RestoredDamage::TargetRemoved).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_stale_names_after_a_fallback_replay(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, article) = replay_after_damaged_restore(&app, RestoredDamage::Unreadable).await;
    let current = app
        .send(
            Method::GET,
            &format!("/api/v1/articles/{article}"),
            None,
            None,
        )
        .await
        .body;
    let generation = app
        .send(
            Method::GET,
            &format!("/api/v1/articles/{article}/redaction-generation"),
            Some(&admin),
            None,
        )
        .await
        .body["redaction_generation"]
        .as_u64()
        .unwrap();
    let mut stale = current["document"].clone();
    stale["nodes"][GROUP]["name"] = json!(LAYER_SECRET);
    let publish = |known: u64| {
        json!({
            "base_revision_id": current["revision"]["id"],
            "summary": "Rename",
            "document": stale,
            "redaction_generation": known
        })
    };
    let path = format!("/api/v1/articles/{article}/revisions");

    let rejected = app
        .send(
            Method::POST,
            &path,
            Some(&admin),
            Some(&publish(generation - 1)),
        )
        .await;
    assert_eq!(rejected.status, StatusCode::CONFLICT, "{}", rejected.body);
    assert_eq!(rejected.error_code(), "redacted_content");
    let fresh = app
        .send(
            Method::POST,
            &path,
            Some(&admin),
            Some(&publish(generation)),
        )
        .await;
    assert_eq!(fresh.status, StatusCode::CREATED, "{}", fresh.body);
}

async fn replay_unreadable_profile(app: &TestApp, is_draft_readable: bool) {
    let admin = app.sign_in_administrator("admin_profile_names").await;
    let owner = app.sign_in("jane").await;
    let published = grouped(profile_document("Jane", SECRET), LAYER_SECRET);
    app.publish_profile(&owner, &published).await;
    let base: Uuid =
        sqlx::query_scalar("SELECT revision_id FROM profile_documents WHERE identity_id = $1")
            .bind(owner.user_id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    let draft = app
        .create_draft(
            &owner,
            &json!({
                "kind": "profile",
                "base_revision_id": base,
                "document": draft_without_target(published)
            }),
        )
        .await;
    app.initialize_register("admin_profile_names").await;
    app.snapshot().await;
    let executed = app
        .execute(
            &admin,
            &json!({
                "id": Uuid::now_v7(),
                "category": "privacy",
                "case_reference": CASE,
                "subject": { "type": "profile", "username": "jane" },
                "targets": { "elements": [PARAGRAPH] }
            }),
        )
        .await;
    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    assert_group_unnamed(&app.read_draft(&owner, &draft).await["document"]);

    app.restore(true).await;
    assert!(app.stored_draft(&draft).await.contains(LAYER_SECRET));
    sqlx::query(
        "UPDATE profile_documents SET document = jsonb_set(document, '{schema}', '999')
         WHERE identity_id = $1",
    )
    .bind(owner.user_id)
    .execute(&app.pool)
    .await
    .unwrap();
    if !is_draft_readable {
        app.make_draft_unreadable(&draft).await;
    }
    let unnamed = app.stored_draft_without_group_name(&draft).await;
    let report = app.replay("admin_profile_names").await;

    assert_eq!(report.entries[0].drafts, 1, "{report}");
    if is_draft_readable {
        assert_group_unnamed(&app.read_draft(&owner, &draft).await["document"]);
    } else {
        assert_eq!(app.stored_draft(&draft).await, unnamed);
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn clears_every_profile_draft_name_when_the_restored_document_is_unreadable(pool: PgPool) {
    let app = TestApp::new(pool);
    replay_unreadable_profile(&app, true).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn clears_only_the_names_of_unreadable_profile_drafts(pool: PgPool) {
    let app = TestApp::new(pool);
    replay_unreadable_profile(&app, false).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_profile_draft_names_when_a_known_redaction_removed_the_targets(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner) = profile_fixture(&app).await;
    let draft = app
        .create_draft(
            &owner,
            &json!({
                "kind": "profile",
                "document": draft_without_target(grouped(profile_document("Jane", SECRET), LAYER_SECRET))
            }),
        )
        .await;
    let first = Uuid::now_v7();
    let mut request = profile_request(first);
    request["targets"] = json!({ "elements": [INTRO] });
    let executed = app.execute(&admin, &request).await;
    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    let named = app.stored_draft(&draft).await;
    assert!(named.contains(LAYER_SECRET), "{named}");
    let second = Uuid::now_v7();
    std::fs::copy(
        app.register_file(&format!("{first}.json")),
        app.register_file(&format!("{second}.json")),
    )
    .unwrap();
    app.edit_entry(second, |entry| {
        entry["id"] = json!(second);
        entry["targets"]["elements"] = json!([PARAGRAPH]);
        entry["retired"] = json!([PARAGRAPH]);
        entry["affected"]["mapping"] = json!({ PARAGRAPH: Uuid::now_v7() });
    });

    let report = app.replay("admin_profile").await;

    assert_eq!(report.entries[0].unresolved, 0, "{report}");
    assert_eq!(report.entries[0].drafts, 0, "{report}");
    assert_eq!(app.stored_draft(&draft).await, named);
}
