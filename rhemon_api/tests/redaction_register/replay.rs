// SPDX-License-Identifier: AGPL-3.0-only

use axum::http::{Method, StatusCode};
use rhemon_api::{
    document_reads::DocumentReads,
    redactions::{check_redaction_case, init_redaction_register},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    CASE, PARAGRAPH, TestApp, paragraph_id, request,
    support::{ALPHA, Part, Story, story_document},
};

enum Step {
    Retell(&'static str),
    Redact(&'static [usize], &'static [Part], &'static [usize]),
}

async fn replay_from_every_restore_point(pool: PgPool, name: &str, steps: &[Step]) {
    let app = TestApp::new(pool);
    let mut story = app.start_story(name).await;
    let mut entries_before = Vec::new();
    let mut entries = 0;
    for (position, step) in steps.iter().enumerate() {
        app.snapshot_as(&format!("s{position}")).await;
        entries_before.push(entries);
        match step {
            Step::Retell(prefix) => app.retell(&mut story, prefix).await,
            Step::Redact(revisions, parts, summaries) => {
                app.redact_story(&mut story, revisions, parts, summaries)
                    .await;
                entries += 1;
            }
        }
    }
    app.assert_removed(&story.article, &story.removed).await;
    let unchanged = app.replay(&Story::username(name)).await;
    assert!(unchanged.entries.is_empty(), "{unchanged}");

    for (position, known) in entries_before.into_iter().enumerate().rev() {
        app.restore_from(&format!("s{position}"), true).await;
        let report = app.replay(&Story::username(name)).await;
        assert_eq!(report.entries.len(), entries - known, "{report}");
        assert_eq!(report.verified, entries, "{report}");
        app.assert_story_removed(&story, &report).await;
        let again = app.replay(&Story::username(name)).await;
        assert!(again.entries.is_empty(), "{again}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn replays_the_same_element_removed_from_separate_revisions(pool: PgPool) {
    let steps = [
        Step::Retell("two"),
        Step::Retell("three"),
        Step::Redact(&[0], &[Part::Alpha], &[]),
        Step::Redact(&[1], &[Part::Alpha], &[]),
    ];
    replay_from_every_restore_point(pool, "same", &steps).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn replays_the_same_element_removed_twice_from_one_revision(pool: PgPool) {
    let steps = [
        Step::Retell("two"),
        Step::Retell("three"),
        Step::Redact(&[0, 1], &[Part::Alpha], &[]),
        Step::Redact(&[0, 1], &[Part::Alpha, Part::Beta], &[]),
    ];
    replay_from_every_restore_point(pool, "twice", &steps).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn replays_a_title_removed_from_separate_revisions(pool: PgPool) {
    let steps = [
        Step::Retell("two"),
        Step::Retell("three"),
        Step::Redact(&[0], &[Part::Title], &[]),
        Step::Redact(&[1], &[Part::Title], &[]),
    ];
    replay_from_every_restore_point(pool, "title", &steps).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn replays_an_element_and_then_its_section(pool: PgPool) {
    let steps = [
        Step::Retell("two"),
        Step::Retell("three"),
        Step::Redact(&[0], &[Part::Delta], &[]),
        Step::Redact(&[1], &[Part::Section], &[]),
        Step::Redact(&[0], &[Part::Section], &[]),
    ];
    replay_from_every_restore_point(pool, "parent", &steps).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn replays_a_section_and_then_its_elements_elsewhere(pool: PgPool) {
    let steps = [
        Step::Retell("two"),
        Step::Retell("three"),
        Step::Redact(&[0], &[Part::Section], &[]),
        Step::Redact(&[1], &[Part::SectionTitle], &[]),
        Step::Redact(&[1], &[Part::Delta], &[]),
    ];
    replay_from_every_restore_point(pool, "nested", &steps).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn replays_an_element_and_then_a_summary(pool: PgPool) {
    let steps = [
        Step::Retell("two"),
        Step::Retell("three"),
        Step::Redact(&[0], &[Part::Alpha], &[]),
        Step::Redact(&[1], &[], &[0, 1]),
        Step::Redact(&[1], &[Part::Alpha], &[]),
    ];
    replay_from_every_restore_point(pool, "summary", &steps).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn replays_a_summary_of_the_restored_head_next_to_an_element(pool: PgPool) {
    let steps = [
        Step::Retell("two"),
        Step::Retell("three"),
        Step::Redact(&[0], &[Part::Alpha], &[1]),
        Step::Redact(&[1], &[Part::Alpha, Part::Title], &[0]),
    ];
    replay_from_every_restore_point(pool, "headsummary", &steps).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn replays_the_removal_of_an_element_that_an_earlier_one_renamed(pool: PgPool) {
    let steps = [
        Step::Retell("two"),
        Step::Retell("three"),
        Step::Redact(&[0], &[Part::Alpha, Part::Title], &[]),
        Step::Retell("four"),
        Step::Redact(&[2], &[Part::Alpha, Part::Title], &[]),
        Step::Retell("five"),
        Step::Redact(&[1, 3], &[Part::Alpha, Part::Section, Part::Title], &[3]),
    ];
    replay_from_every_restore_point(pool, "renamed", &steps).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn finds_every_element_whose_earlier_removal_was_lost(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut story = app.start_story("lost").await;
    app.retell(&mut story, "two").await;
    app.snapshot().await;
    let lost = app
        .redact_story(&mut story, &[0], &[Part::Alpha], &[])
        .await;
    app.redact_story(&mut story, &[1], &[Part::Alpha, Part::Delta], &[])
        .await;
    app.restore(true).await;
    std::fs::remove_file(app.register_file(&format!("{lost}.json"))).unwrap();

    let report = app.replay(&Story::username("lost")).await;

    assert_eq!(report.entries.len(), 1, "{report}");
    assert_eq!(report.entries[0].fallbacks, 0, "{report}");
    let removed = ["twoalpha".to_owned(), "twodelta".to_owned()];
    app.assert_removed(&story.article, &removed).await;
    let reads = app.public_reads(&story.article).await;
    assert!(reads.contains("twobeta"), "{reads}");
}

#[sqlx::test(migrations = "../migrations")]
async fn renews_the_search_version_and_the_title_of_the_restored_head(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut story = app.start_story("searched").await;
    app.retell(&mut story, "two").await;
    app.snapshot().await;
    app.retell(&mut story, "three").await;
    for revision in [0, 1] {
        app.redact_story(&mut story, &[revision], &[Part::Title], &[])
            .await;
    }
    app.restore(true).await;
    let version = app.search_version(&story.article).await;

    let report = app.replay("admin_searched").await;

    app.assert_story_removed(&story, &report).await;
    assert!(app.search_version(&story.article).await > version);
    let title: (String, bool) =
        sqlx::query_as("SELECT title, title_redacted FROM articles WHERE id = $1")
            .bind(Uuid::parse_str(&story.article).unwrap())
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(title, (String::new(), true));
}

#[sqlx::test(migrations = "../migrations")]
async fn records_the_cleared_summary_of_a_re_resolved_revision(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut story = app.start_story("resolved").await;
    app.retell(&mut story, "two").await;
    app.retell(&mut story, "three").await;
    app.snapshot().await;
    app.redact_story(&mut story, &[0, 1], &[Part::Alpha], &[0])
        .await;
    app.restore(true).await;
    app.retell(&mut story, "unlisted").await;

    let report = app.replay("admin_resolved").await;

    assert!(report.entries[0].re_resolved > 0, "{report}");
    story
        .removed
        .extend(["unlistedalpha".to_owned(), "unlistedsummary".to_owned()]);
    app.assert_removed(&story.article, &story.removed).await;
    let summaries: Value = sqlx::query_scalar("SELECT affected -> 'summaries' FROM redactions")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let summaries = summaries.to_string();
    assert!(summaries.contains(&story.revisions[0]), "{summaries}");
    assert!(summaries.contains(&story.revisions[3]), "{summaries}");
    assert!(!summaries.contains(&story.revisions[1]), "{summaries}");
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_a_listed_revision_entirely_when_no_target_is_found(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut story = app.start_story("unmatched").await;
    app.retell(&mut story, "two").await;
    app.snapshot().await;
    app.retell(&mut story, "three").await;
    let id = app
        .redact_story(&mut story, &[1], &[Part::Alpha], &[])
        .await;
    app.edit_entry(id, |entry| {
        let unknown = Uuid::now_v7();
        entry["retired"] = json!([unknown]);
        entry["targets"]["elements"] = json!([unknown]);
        entry["affected"]["mapping"] = json!({ unknown.to_string(): Uuid::now_v7() });
    });
    app.restore(true).await;

    let report = app.replay("admin_unmatched").await;

    assert_eq!(report.entries[0].unresolved, 1, "{report}");
    assert!(report.to_string().contains("unresolved 1"), "{report}");
    story
        .removed
        .extend(["twotitle", "twobeta", "twodelta", "twosummary"].map(str::to_owned));
    app.assert_removed(&story.article, &story.removed).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn adds_a_missing_mapping_before_falling_back(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut story = app.start_story("unmapped").await;
    app.retell(&mut story, "two").await;
    app.retell(&mut story, "three").await;
    app.snapshot().await;
    let id = app
        .redact_story(&mut story, &[0, 1], &[Part::Alpha, Part::Section], &[])
        .await;
    app.edit_entry(id, |entry| {
        let mapping = entry["affected"]["mapping"].as_object_mut().unwrap();
        let first = mapping.keys().next().unwrap().clone();
        mapping.remove(&first).unwrap();
    });
    app.restore(true).await;

    let report = app.replay("admin_unmapped").await;

    app.assert_story_removed(&story, &report).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn clears_the_summary_with_the_marker_document(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut story = app.start_story("unreadable").await;
    app.retell(&mut story, "two").await;
    app.retell(&mut story, "three").await;
    app.snapshot().await;
    app.redact_story(&mut story, &[0], &[Part::Alpha], &[])
        .await;
    app.restore(true).await;
    app.make_unreadable("onesummary").await;

    let report = app.replay("admin_unreadable").await;

    assert_eq!(report.entries[0].fallbacks, 1, "{report}");
    story
        .removed
        .extend(["onetitle", "onebeta", "onesummary"].map(str::to_owned));
    app.assert_removed(&story.article, &story.removed).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn rewrites_drafts_even_when_the_restored_head_is_unreadable(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut story = app.start_story("drafted").await;
    app.retell(&mut story, "two").await;
    let created = app
        .send(
            Method::POST,
            "/api/v1/drafts",
            Some(&story.admin),
            Some(&json!({
                "kind": "article",
                "article_id": story.article,
                "base_revision_id": story.revisions[1],
                "document": story_document("draft")
            })),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    app.snapshot().await;
    app.redact_story(&mut story, &[0], &[Part::Alpha], &[])
        .await;

    app.restore(true).await;
    let readable = app.replay("admin_drafted").await;
    assert_eq!(readable.entries[0].drafts, 1, "{readable}");
    assert!(!app.only_draft().await.contains(ALPHA));

    app.restore(true).await;
    assert!(app.only_draft().await.contains(ALPHA));
    app.make_unreadable("twosummary").await;
    let report = app.replay("admin_drafted").await;

    assert_eq!(report.entries[0].drafts, 1, "{report}");
    assert!(!app.only_draft().await.contains(ALPHA));
    let audited: Value = sqlx::query_scalar(
        "SELECT details FROM audit_log_entries
         WHERE action = 'content.redaction_replayed' ORDER BY id DESC LIMIT 1",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(audited["drafts"], 1);
    story
        .removed
        .extend(["twotitle", "twobeta", "twosummary"].map(str::to_owned));
    app.assert_removed(&story.article, &story.removed).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn lists_renamed_elements_in_the_dry_run_and_the_case(pool: PgPool) {
    let app = TestApp::new(pool);
    let fixture = app.fixture("images").await;
    init_redaction_register(&app.pool, Some(&app.register), Some("admin_images"), true)
        .await
        .unwrap();
    let first = json!({ "revisions": [fixture.first], "elements": [PARAGRAPH] });
    app.execute(
        &fixture.admin,
        &request(Uuid::now_v7(), &fixture.article, &first),
    )
    .await;
    let renamed = paragraph_id(&app.stored_document(&fixture.head).await);
    assert_ne!(renamed, PARAGRAPH);

    let second = json!({ "revisions": [fixture.second], "elements": [PARAGRAPH] });
    let response = app
        .redact(
            &fixture.admin,
            &request(Uuid::now_v7(), &fixture.article, &second),
        )
        .await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(
        response.body["renamed_elements"],
        json!([{ "revision_id": fixture.head, "element_id": renamed }])
    );
    let report = check_redaction_case(&app.pool, &DocumentReads::default(), CASE)
        .await
        .unwrap()
        .to_string();
    let line = |revision: &str| format!("renamed article {} revision {revision}", fixture.article);
    assert!(
        report.contains(&format!("{} element {renamed}", line(&fixture.head))),
        "{report}"
    );
    assert!(!report.contains(&line(&fixture.first)), "{report}");
}
