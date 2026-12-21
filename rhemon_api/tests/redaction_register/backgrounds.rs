// SPDX-License-Identifier: AGPL-3.0-only

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    CASE, HEADING, INTRO, PARAGRAPH, ROOT, SECRET, TestApp, document, profile_document, request,
};

const OWN_TEXT: &str = "Own text of the draft.";

fn with_background(mut document: Value, media: Uuid) -> Value {
    document["nodes"][ROOT]["style"] =
        json!({ "background": { "image": { "media": media, "fit": "cover" } } });
    document
}

fn with_own_ids(document: &Value) -> Value {
    let renamed = [HEADING, INTRO, PARAGRAPH]
        .iter()
        .fold(document.to_string(), |text, id| {
            text.replace(id, &id.replace("-8000-", "-9000-"))
        });
    serde_json::from_str(&renamed).unwrap()
}

fn root_style(document: &Value) -> &Value {
    &document["nodes"][ROOT]["style"]
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_the_background_of_a_removed_revision_from_drafts(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_background").await;
    let removed = app.insert_media(&admin, "ready").await;
    let kept = app.insert_media(&admin, "ready").await;
    let created = app.create_article(&admin, "background", SECRET).await;
    let article = created.body["id"].as_str().unwrap();
    let mut revisions = vec![created.body["revision"]["id"].as_str().unwrap().to_owned()];
    for document in [
        with_background(document("Rhemon", SECRET), removed),
        with_background(with_own_ids(&document("Rhemon", "Corrected.")), kept),
    ] {
        let base = revisions.last().unwrap();
        let published = app.publish(&admin, article, base, document).await;
        assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
        revisions.push(
            published.body["revision"]["id"]
                .as_str()
                .unwrap()
                .to_owned(),
        );
    }
    let draft = app
        .create_draft(
            &admin,
            &json!({
                "kind": "article",
                "article_id": article,
                "base_revision_id": revisions[2],
                "document": with_background(with_own_ids(&document("Rhemon", OWN_TEXT)), removed)
            }),
        )
        .await;
    app.initialize_register("admin_background").await;
    app.snapshot().await;

    let targets = json!({ "revisions": [revisions[1]], "elements": "all" });
    let executed = app
        .execute(&admin, &request(Uuid::now_v7(), article, &targets))
        .await;

    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    assert_eq!(executed.body["affected"]["drafts"], 1);
    let head = app.stored_document(&revisions[2]).await;
    let rewritten = app.read_draft(&admin, &draft).await["document"].clone();
    assert_eq!(root_style(&rewritten), root_style(&head));
    assert!(rewritten.to_string().contains(OWN_TEXT));

    app.restore(true).await;
    assert!(app.only_draft().await.contains(&removed.to_string()));
    let report = app.replay("admin_background").await;

    assert_eq!(report.entries[0].drafts, 1, "{report}");
    let replayed = app.read_draft(&admin, &draft).await;
    assert_eq!(replayed["document"], rewritten);
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_the_background_of_a_removed_profile_from_drafts(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_profile").await;
    let owner = app.sign_in("jane").await;
    let removed = app.insert_media(&owner, "ready").await;
    app.publish_profile(
        &owner,
        &with_background(profile_document("Jane", SECRET), removed),
    )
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
                "document": with_background(
                    with_own_ids(&profile_document("Jane", OWN_TEXT)),
                    removed
                )
            }),
        )
        .await;
    app.initialize_register("admin_profile").await;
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
                "targets": { "elements": "all" }
            }),
        )
        .await;

    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    let rewritten = app.read_draft(&owner, &draft).await["document"].clone();
    assert!(root_style(&rewritten).is_null());
    assert!(rewritten.to_string().contains(OWN_TEXT));

    app.restore(true).await;
    app.replay("admin_profile").await;

    let replayed = app.read_draft(&owner, &draft).await;
    assert_eq!(replayed["document"], rewritten);
}

#[sqlx::test(migrations = "../migrations")]
async fn replays_the_removal_of_a_background_that_outlived_the_elements(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_leftover").await;
    let media = app.insert_media(&admin, "ready").await;
    let created = app.create_article(&admin, "leftover", SECRET).await;
    let article = created.body["id"].as_str().unwrap();
    let mut base = created.body["revision"]["id"].as_str().unwrap().to_owned();
    let mut revisions = Vec::new();
    for document in [
        with_background(document("Rhemon", SECRET), media),
        with_own_ids(&document("Rhemon", "Corrected.")),
    ] {
        let published = app.publish(&admin, article, &base, document).await;
        assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
        base = published.body["revision"]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        revisions.push(base.clone());
    }
    app.initialize_register("admin_leftover").await;
    let redact = async |elements: Value| {
        let targets = json!({ "revisions": [revisions[0]], "elements": elements });
        let executed = app
            .execute(&admin, &request(Uuid::now_v7(), article, &targets))
            .await;
        assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    };
    redact(json!([HEADING, INTRO])).await;
    assert!(!root_style(&app.stored_document(&revisions[0]).await).is_null());
    app.snapshot().await;
    redact(json!("all")).await;
    app.restore(true).await;

    let report = app.replay("admin_leftover").await;

    assert_eq!(report.entries.len(), 1, "{report}");
    assert_eq!(report.entries[0].redacted, 1, "{report}");
    assert!(root_style(&app.stored_document(&revisions[0]).await).is_null());
}
