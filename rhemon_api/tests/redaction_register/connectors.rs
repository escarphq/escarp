// SPDX-License-Identifier: AGPL-3.0-only

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    CASE, HEADING, INTRO, PARAGRAPH, ROOT, SECRET, TestApp, document_with_block, profile_document,
    request,
};

const GROUP: &str = "00000000-0000-7000-8000-0000000000e1";
const SHAPE: &str = "00000000-0000-7000-8000-0000000000e2";
const CONNECTOR: &str = "00000000-0000-7000-8000-0000000000e3";
const COPIED_CONNECTOR: &str = "00000000-0000-7000-8000-0000000000e4";
const OWN_BLOCK: &str = "00000000-0000-7000-8000-0000000000e5";
const OWN_TEXT: &str = "Own text of the draft.";
const SECRET_RELATION: &str = "Secret relation to a private person.";

fn grouped(mut document: Value) -> Value {
    document["nodes"][ROOT]["children"] = json!([HEADING, GROUP, SHAPE]);
    document["nodes"][GROUP] = json!({ "type": "group", "children": [INTRO] });
    document["nodes"][SHAPE] = json!({ "type": "shape", "shape": "rectangle", "fill": "#336699" });
    document
}

fn connected(mut document: Value, connector: &str) -> Value {
    document["nodes"][ROOT]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!(connector));
    document["nodes"][connector] = json!({
        "type": "connector",
        "from": { "node": GROUP },
        "to": { "node": SHAPE },
        "stroke": { "color": "#112233", "width": 2 },
        "alt": SECRET_RELATION
    });
    document
}

fn own_draft(mut document: Value) -> Value {
    document["nodes"][INTRO]["blocks"] = json!([{
        "type": "paragraph",
        "id": OWN_BLOCK,
        "content": [{ "type": "text", "text": OWN_TEXT }]
    }]);
    connected(document, COPIED_CONNECTOR)
}

fn assert_relation_cleared(draft: &Value) {
    assert!(draft.to_string().contains(OWN_TEXT), "{draft}");
    assert_eq!(draft["nodes"][COPIED_CONNECTOR]["type"], "connector");
    assert!(!draft.to_string().contains(SECRET_RELATION), "{draft}");
}

#[sqlx::test(migrations = "../migrations")]
async fn replays_cleared_connectors_to_groups_that_held_removed_text(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_grouped").await;
    let created = app
        .send(
            Method::POST,
            "/api/v1/articles",
            Some(&admin),
            Some(&json!({
                "slug": "grouped",
                "language": "en",
                "summary": "Create article",
                "document": connected(grouped(document_with_block("Rhemon", SECRET, PARAGRAPH)), CONNECTOR)
            })),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let article = created.body["id"].as_str().unwrap().to_owned();
    let first = created.body["revision"]["id"].as_str().unwrap().to_owned();
    let corrected = grouped(document_with_block("Rhemon", "Corrected.", PARAGRAPH));
    let published = app.publish(&admin, &article, &first, corrected).await;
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
                "document": own_draft(grouped(document_with_block("Rhemon", SECRET, PARAGRAPH)))
            }),
        )
        .await;
    app.initialize_register("admin_grouped").await;
    app.snapshot().await;

    let targets = json!({ "revisions": [first], "elements": [PARAGRAPH] });
    let executed = app
        .execute(&admin, &request(Uuid::now_v7(), &article, &targets))
        .await;

    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    assert_eq!(executed.body["affected"]["drafts"], 1);
    let rewritten = app.read_draft(&admin, &draft).await["document"].clone();
    assert_relation_cleared(&rewritten);

    app.restore(true).await;
    assert!(app.only_draft().await.contains(SECRET_RELATION));
    let report = app.replay("admin_grouped").await;

    assert_eq!(report.entries[0].drafts, 1, "{report}");
    let replayed = app.read_draft(&admin, &draft).await;
    assert_eq!(replayed["document"], rewritten);
}

#[sqlx::test(migrations = "../migrations")]
async fn clears_profile_connectors_to_groups_that_held_removed_text(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_profile_group").await;
    let owner = app.sign_in("jane").await;
    app.publish_profile(&owner, &grouped(profile_document("Jane", SECRET)))
        .await;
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
                "document": own_draft(grouped(profile_document("Jane", SECRET)))
            }),
        )
        .await;
    app.initialize_register("admin_profile_group").await;
    app.snapshot().await;

    let executed = app
        .execute(
            &admin,
            &json!({
                "id": Uuid::now_v7(),
                "category": "privacy",
                "case_reference": CASE,
                "dry_run": true,
                "subject": { "type": "profile", "username": "jane" },
                "targets": { "elements": [PARAGRAPH] }
            }),
        )
        .await;

    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    assert_eq!(executed.body["affected"]["drafts"], 1);
    let rewritten = app.read_draft(&owner, &draft).await["document"].clone();
    assert_relation_cleared(&rewritten);

    app.restore(true).await;
    assert!(app.only_draft().await.contains(SECRET_RELATION));
    let report = app.replay("admin_profile_group").await;

    assert_eq!(report.entries[0].drafts, 1, "{report}");
    let replayed = app.read_draft(&owner, &draft).await;
    assert_eq!(replayed["document"], rewritten);
}
