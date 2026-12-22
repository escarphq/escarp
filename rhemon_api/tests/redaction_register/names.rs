// SPDX-License-Identifier: AGPL-3.0-only

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::{HEADING, INTRO, PARAGRAPH, ROOT, SECRET, TestApp, document, request};

const SECTION: &str = "00000000-0000-7000-8000-0000000000f1";
const SECTION_HEADING: &str = "00000000-0000-7000-8000-0000000000f2";
const OWN_BLOCK: &str = "00000000-0000-7000-8000-0000000000f3";
const OWN_TEXT: &str = "Own text of the draft.";
const LAYER_SECRET: &str = "Layer about the private person";
const SECTION_SECRET: &str = "Chapter on the private person";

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
