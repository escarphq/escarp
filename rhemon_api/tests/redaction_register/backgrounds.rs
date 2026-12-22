// SPDX-License-Identifier: AGPL-3.0-only

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    CASE, HEADING, INTRO, PARAGRAPH, ROOT, SECRET, Session, TestApp, document, profile_document,
    request,
};

const FIGURE: &str = "00000000-0000-7000-8000-000000000005";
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

impl TestApp {
    async fn publish_revisions(
        &self,
        author: &Session,
        slug: &str,
        documents: impl IntoIterator<Item = Value>,
    ) -> (String, Vec<String>) {
        let created = self.create_article(author, slug, SECRET).await;
        let article = created.body["id"].as_str().unwrap().to_owned();
        let mut base = created.body["revision"]["id"].as_str().unwrap().to_owned();
        let mut revisions = Vec::new();
        for document in documents {
            let published = self.publish(author, &article, &base, document).await;
            assert_eq!(published.status, StatusCode::CREATED, "{}", published.body);
            base = published.body["revision"]["id"]
                .as_str()
                .unwrap()
                .to_owned();
            revisions.push(base.clone());
        }
        (article, revisions)
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_the_background_of_a_removed_revision_from_drafts(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_background").await;
    let removed = app.insert_media(&admin, "ready").await;
    let kept = app.insert_media(&admin, "ready").await;
    let (article, revisions) = app
        .publish_revisions(
            &admin,
            "background",
            [
                with_background(document("Rhemon", SECRET), removed),
                with_background(with_own_ids(&document("Rhemon", "Corrected.")), kept),
            ],
        )
        .await;
    let draft = app
        .create_draft(
            &admin,
            &json!({
                "kind": "article",
                "article_id": article,
                "base_revision_id": revisions[1],
                "document": with_background(with_own_ids(&document("Rhemon", OWN_TEXT)), removed)
            }),
        )
        .await;
    let reader = app.sign_in("jane").await;
    let shared = with_background(with_own_ids(&document("Rhemon", OWN_TEXT)), kept);
    let shared_draft = app
        .create_draft(
            &reader,
            &json!({
                "kind": "article",
                "article_id": article,
                "base_revision_id": revisions[1],
                "document": shared
            }),
        )
        .await;
    let shared = app.read_draft(&reader, &shared_draft).await["document"].clone();
    app.initialize_register("admin_background").await;
    app.snapshot().await;

    let targets = json!({ "revisions": [revisions[0]], "elements": "all" });
    let executed = app
        .execute(&admin, &request(Uuid::now_v7(), &article, &targets))
        .await;

    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    assert_eq!(executed.body["affected"]["drafts"], 1);
    let rewritten = app.read_draft(&admin, &draft).await["document"].clone();
    assert!(root_style(&rewritten).is_null());
    assert!(rewritten.to_string().contains(OWN_TEXT));

    assert_eq!(
        app.read_draft(&reader, &shared_draft).await["document"],
        shared
    );

    app.restore(true).await;
    let report = app.replay("admin_background").await;

    assert_eq!(report.entries[0].drafts, 1, "{report}");
    let scanned: Option<String> = sqlx::query_scalar(
        "SELECT affected ->> 'drafts' FROM redactions WHERE replay_of IS NOT NULL",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(scanned.as_deref(), Some("1"));
    let replayed = app.read_draft(&admin, &draft).await;
    assert_eq!(replayed["document"], rewritten);
    assert_eq!(
        app.read_draft(&reader, &shared_draft).await["document"],
        shared
    );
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
    let (article, revisions) = app
        .publish_revisions(
            &admin,
            "leftover",
            [
                with_background(document("Rhemon", SECRET), media),
                with_own_ids(&document("Rhemon", "Corrected.")),
            ],
        )
        .await;
    app.initialize_register("admin_leftover").await;
    let redact = async |elements: Value| {
        let targets = json!({ "revisions": [revisions[0]], "elements": elements });
        let executed = app
            .execute(&admin, &request(Uuid::now_v7(), &article, &targets))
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

#[sqlx::test(migrations = "../migrations")]
async fn drafts_take_no_background_from_a_moderated_head(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_moderated").await;
    let removed = app.insert_media(&admin, "ready").await;
    let moderated = app.insert_media(&admin, "ready").await;
    let mut head = with_background(with_own_ids(&document("Rhemon", "Corrected.")), moderated);
    head["nodes"][ROOT]["style"]["background"]["color"] = json!("#123456");
    let (article, revisions) = app
        .publish_revisions(
            &admin,
            "moderated",
            [with_background(document("Rhemon", SECRET), removed), head],
        )
        .await;
    let draft = app
        .create_draft(
            &admin,
            &json!({
                "kind": "article",
                "article_id": article,
                "base_revision_id": revisions[1],
                "document": with_background(with_own_ids(&document("Rhemon", OWN_TEXT)), removed)
            }),
        )
        .await;
    app.initialize_register("admin_moderated").await;
    let moderation = app.remove_media(&admin, moderated).await;
    assert!(moderation.status.is_success(), "{}", moderation.body);
    app.snapshot().await;

    let targets = json!({ "revisions": [revisions[0]], "elements": "all" });
    let executed = app
        .execute(&admin, &request(Uuid::now_v7(), &article, &targets))
        .await;

    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    let rewritten = app.read_draft(&admin, &draft).await["document"].clone();
    assert!(root_style(&rewritten).is_null());
    assert!(rewritten.to_string().contains(OWN_TEXT));

    app.restore(true).await;
    app.replay("admin_moderated").await;

    let replayed = app.read_draft(&admin, &draft).await;
    assert_eq!(replayed["document"], rewritten);
}

#[sqlx::test(migrations = "../migrations")]
async fn drafts_take_a_head_style_without_its_moderated_background(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_node_style").await;
    let moderated = app.insert_media(&admin, "ready").await;
    let mut head = document("Rhemon", "Corrected.");
    head["nodes"][INTRO]["style"] = json!({
        "background": { "color": "#123456", "image": { "media": moderated, "fit": "cover" } }
    });
    let (article, revisions) = app
        .publish_revisions(&admin, "node-style", [document("Rhemon", SECRET), head])
        .await;
    let draft = app
        .create_draft(
            &admin,
            &json!({
                "kind": "article",
                "article_id": article,
                "base_revision_id": revisions[1],
                "document": document("Rhemon", OWN_TEXT)
            }),
        )
        .await;
    app.initialize_register("admin_node_style").await;
    let moderation = app.remove_media(&admin, moderated).await;
    assert!(moderation.status.is_success(), "{}", moderation.body);

    let targets = json!({ "revisions": [revisions[0]], "elements": "all" });
    let executed = app
        .execute(&admin, &request(Uuid::now_v7(), &article, &targets))
        .await;

    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    assert_eq!(executed.body["affected"]["drafts"], 1);
    let rewritten = app.read_draft(&admin, &draft).await["document"].clone();
    let text = rewritten["nodes"]
        .as_object()
        .unwrap()
        .values()
        .find(|node| node["type"] == "text")
        .unwrap();
    assert_eq!(
        text["style"],
        json!({ "background": { "color": "#123456" } })
    );
    assert!(!rewritten.to_string().contains(&moderated.to_string()));
}

#[sqlx::test(migrations = "../migrations")]
async fn drafts_keep_their_background_when_the_removed_revision_had_none(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_unstyled").await;
    let media = app.insert_media(&admin, "ready").await;
    let mut with_figure = document("Rhemon", SECRET);
    with_figure["nodes"][FIGURE] = json!({ "type": "figure", "media": media, "alt": "An image" });
    with_figure["nodes"][ROOT]["children"] = json!([HEADING, INTRO, FIGURE]);
    let (article, revisions) = app
        .publish_revisions(
            &admin,
            "unstyled",
            [with_figure, with_own_ids(&document("Rhemon", "Corrected."))],
        )
        .await;
    let stale = with_background(document("Rhemon", OWN_TEXT), media);
    let draft = app
        .create_draft(
            &admin,
            &json!({
                "kind": "article",
                "article_id": article,
                "base_revision_id": revisions[1],
                "document": stale
            }),
        )
        .await;
    app.initialize_register("admin_unstyled").await;
    app.snapshot().await;

    let targets = json!({ "revisions": [revisions[0]], "elements": "all" });
    let executed = app
        .execute(&admin, &request(Uuid::now_v7(), &article, &targets))
        .await;

    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    assert_eq!(executed.body["affected"]["drafts"], 1);
    let rewritten = app.read_draft(&admin, &draft).await["document"].clone();
    assert_eq!(root_style(&rewritten), root_style(&stale));

    let version: i64 =
        sqlx::query_scalar("UPDATE document_drafts SET document = $1 RETURNING version::bigint")
            .bind(&stale)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    let saved = app
        .send(
            Method::PUT,
            &format!("/api/v1/drafts/{draft}"),
            Some(&admin),
            Some(&json!({ "version": version, "document": rewritten })),
        )
        .await;
    assert_eq!(saved.status, StatusCode::CONFLICT, "{}", saved.body);
    let healed = app.read_draft(&admin, &draft).await;
    assert_eq!(healed["document"], rewritten);

    app.restore(true).await;
    app.replay("admin_unstyled").await;
    let replayed = app.read_draft(&admin, &draft).await;
    assert_eq!(replayed["document"], rewritten);
}
