// SPDX-License-Identifier: AGPL-3.0-only

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::{Session, TestApp, document, undetermined_articles::insert_undetermined_article};

const ADDRESSES_MIGRATION: i64 = 20_261_220_130_000;
const ADDRESS_IDS_MIGRATION: i64 = 20_261_221_140_000;
const REMOVED_SLUG: &str = "jane-secret";

struct Renamed {
    article: String,
    entry: Uuid,
}

async fn redact_the_former_address(app: &TestApp) -> Renamed {
    let admin = app.sign_in_administrator("admin_address").await;
    let created = app.create_article(&admin, REMOVED_SLUG, "Text.").await;
    let article = created.body["id"].as_str().unwrap().to_owned();
    app.initialize_register("admin_address").await;
    app.snapshot().await;
    app.rename(&admin, &article, REMOVED_SLUG, "neutral-name")
        .await;
    let address = app.address_id(&article, "en", REMOVED_SLUG).await;
    let entry = app.redact_address(&admin, &article, address).await;
    Renamed { article, entry }
}

async fn assert_moved_to_a_neutral_address(app: &TestApp, article: &str) {
    app.assert_removed(article, &[REMOVED_SLUG.to_owned()])
        .await;
    assert_eq!(app.resolves("en:jane-secret").await, StatusCode::NOT_FOUND);
    let slug: String = sqlx::query_scalar("SELECT slug FROM articles WHERE id = $1")
        .bind(Uuid::parse_str(article).unwrap())
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert!(slug.starts_with("removed-"), "{slug}");
    app.check().await.unwrap();
}

async fn restore_to_before(app: &TestApp, migrations: &[i64], clock: &str) {
    app.restore(true).await;
    app.without_triggers("UPDATE article_addresses SET id = gen_random_uuid()")
        .await;
    for migration in migrations {
        sqlx::query(
            "UPDATE _sqlx_migrations SET installed_on = $2::timestamptz WHERE version = $1",
        )
        .bind(migration)
        .bind(clock)
        .execute(&app.pool)
        .await
        .unwrap();
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn moves_a_restored_article_away_from_a_removed_address(pool: PgPool) {
    let app = TestApp::new(pool);
    let renamed = redact_the_former_address(&app).await;
    app.restore(true).await;
    assert_eq!(app.resolves("en:jane-secret").await, StatusCode::OK);

    let report = app.replay("admin_address").await;

    assert_eq!(report.entries[0].addresses, 1);
    assert_eq!(report.entries[0].missing_addresses, 0);
    assert_moved_to_a_neutral_address(&app, &renamed.article).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn finds_an_address_again_after_a_restore_to_before_the_migration(pool: PgPool) {
    let app = TestApp::new(pool);
    let renamed = redact_the_former_address(&app).await;
    let recorded =
        std::fs::read_to_string(app.register_file(&format!("{}.json", renamed.entry))).unwrap();
    assert!(!recorded.contains("jane"), "{recorded}");
    restore_to_before(&app, &[ADDRESS_IDS_MIGRATION], "now").await;

    let report = app.replay("admin_address").await;

    assert_eq!(report.entries[0].addresses, 1);
    assert_eq!(report.entries[0].missing_addresses, 0);
    assert!(!report.entries[0].addresses_unidentified);
    assert_moved_to_a_neutral_address(&app, &renamed.article).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_every_earlier_address_when_none_can_be_identified(pool: PgPool) {
    let app = TestApp::new(pool);
    let renamed = redact_the_former_address(&app).await;
    app.edit_entry(renamed.entry, |entry| {
        entry["affected"]
            .as_object_mut()
            .unwrap()
            .remove("address_keys")
            .unwrap();
    });
    restore_to_before(&app, &[ADDRESS_IDS_MIGRATION], "now").await;

    let report = app.replay("admin_address").await;

    assert_eq!(report.entries[0].missing_addresses, 1);
    assert!(report.entries[0].addresses_unidentified);
    let output = report.to_string();
    assert!(output.contains("missing addresses 1"), "{output}");
    assert!(output.contains("removed every earlier address for"));
    assert_moved_to_a_neutral_address(&app, &renamed.article).await;
    let audited: Value = sqlx::query_scalar(
        "SELECT details FROM audit_log_entries WHERE action = 'content.redaction_replayed'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(audited["missing_addresses"], 1);
    assert_eq!(audited["addresses_unidentified"], true);
    assert!(app.replay("admin_address").await.entries.is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_every_address_that_the_address_migration_created_again(pool: PgPool) {
    let app = TestApp::new(pool);
    let renamed = redact_the_former_address(&app).await;
    restore_to_before(&app, &[ADDRESSES_MIGRATION, ADDRESS_IDS_MIGRATION], "now").await;
    app.without_triggers(
        "UPDATE article_addresses SET created_at = (
             SELECT installed_on FROM _sqlx_migrations WHERE version = 20261220130000)",
    )
    .await;

    let report = app.replay("admin_address").await;

    assert_eq!(report.entries[0].missing_addresses, 1);
    assert!(report.entries[0].addresses_unidentified);
    assert_moved_to_a_neutral_address(&app, &renamed.article).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_other_addresses_when_the_removed_one_never_existed_here(pool: PgPool) {
    let app = TestApp::new(pool);
    let (_, article, _) = rename_through_a_removed_address(&app).await;

    let report = app.replay("admin_absent").await;

    assert_eq!(report.entries[0].addresses, 0);
    assert_eq!(report.entries[0].missing_addresses, 1);
    assert!(!report.entries[0].addresses_unidentified);
    assert_eq!(app.resolves("en:kept-name").await, StatusCode::OK);
    app.assert_removed(&article, &[REMOVED_SLUG.to_owned()])
        .await;
}

#[sqlx::test(migrations = "../migrations")]
async fn moves_an_article_without_a_language_to_a_neutral_address(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_und").await;
    let article_id = Uuid::now_v7();
    insert_undetermined_article(
        &app.pool,
        article_id,
        admin.user_id,
        REMOVED_SLUG,
        "Rhemon",
        &document("Rhemon", "Text."),
    )
    .await;
    let article = article_id.to_string();
    app.initialize_register("admin_und").await;
    app.snapshot().await;
    let changed = app
        .send(
            Method::PUT,
            &format!("/api/v1/articles/{article}/language"),
            Some(&admin),
            Some(&json!({
                "language": "en",
                "expected_language": "und",
                "slug": "neutral-name",
                "expected_slug": REMOVED_SLUG,
                "reason": "Better name for the subject"
            })),
        )
        .await;
    assert_eq!(changed.status, StatusCode::NO_CONTENT, "{}", changed.body);
    let address = app.address_id(&article, "und", REMOVED_SLUG).await;
    app.redact_address(&admin, &article, address).await;
    app.restore(true).await;

    app.replay("admin_und").await;

    assert_eq!(app.resolves("und:jane-secret").await, StatusCode::NOT_FOUND);
    assert_eq!(app.resolves("jane-secret").await, StatusCode::NOT_FOUND);
    let language: String = sqlx::query_scalar("SELECT language FROM articles WHERE id = $1")
        .bind(article_id)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(language, "und");
    assert_moved_to_a_neutral_address(&app, &article).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_every_address_when_the_restored_host_has_a_slow_clock(pool: PgPool) {
    let app = TestApp::new(pool);
    let renamed = redact_the_former_address(&app).await;
    restore_to_before(
        &app,
        &[ADDRESSES_MIGRATION, ADDRESS_IDS_MIGRATION],
        "2020-01-01T00:00:00Z",
    )
    .await;
    app.without_triggers("UPDATE article_addresses SET created_at = '2020-01-01T00:00:00Z'")
        .await;

    let report = app.replay("admin_address").await;

    assert_eq!(report.entries[0].missing_addresses, 1);
    assert!(report.entries[0].addresses_unidentified);
    assert_moved_to_a_neutral_address(&app, &renamed.article).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_unidentified_addresses_whatever_their_time_says(pool: PgPool) {
    let app = TestApp::new(pool);
    let renamed = redact_the_former_address(&app).await;
    restore_to_before(
        &app,
        &[ADDRESSES_MIGRATION, ADDRESS_IDS_MIGRATION],
        "2020-01-01T00:00:00Z",
    )
    .await;
    app.without_triggers("UPDATE article_addresses SET created_at = now() + interval '1 year'")
        .await;

    app.replay("admin_address").await;

    assert_moved_to_a_neutral_address(&app, &renamed.article).await;
}

async fn rename_through_a_removed_address(app: &TestApp) -> (Session, String, Uuid) {
    let admin = app.sign_in_administrator("admin_absent").await;
    let created = app.create_article(&admin, "kept-name", "Text.").await;
    let article = created.body["id"].as_str().unwrap().to_owned();
    app.initialize_register("admin_absent").await;
    app.snapshot().await;
    app.rename(&admin, &article, "kept-name", REMOVED_SLUG)
        .await;
    app.rename(&admin, &article, REMOVED_SLUG, "final-name")
        .await;
    let address = app.address_id(&article, "en", REMOVED_SLUG).await;
    let entry = app.redact_address(&admin, &article, address).await;
    app.restore(true).await;
    (admin, article, entry)
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_every_address_for_an_entry_without_a_recorded_identity(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, article, entry) = rename_through_a_removed_address(&app).await;
    app.edit_entry(entry, |entry| {
        entry["affected"]
            .as_object_mut()
            .unwrap()
            .remove("address_identity")
            .unwrap();
    });

    let report = app.replay("admin_absent").await;

    assert_eq!(report.entries[0].missing_addresses, 1);
    assert!(report.entries[0].addresses_unidentified);
    assert_eq!(app.resolves("en:kept-name").await, StatusCode::NOT_FOUND);
    let neutral: String = sqlx::query_scalar("SELECT slug FROM articles WHERE id = $1")
        .bind(Uuid::parse_str(&article).unwrap())
        .fetch_one(&app.pool)
        .await
        .unwrap();
    app.rename(&admin, &article, &neutral, "chosen-later").await;

    assert!(app.replay("admin_absent").await.entries.is_empty());
    assert_eq!(app.resolves("en:chosen-later").await, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_a_chosen_address_that_only_looks_neutral(pool: PgPool) {
    let app = TestApp::new(pool);
    let (_, article, entry) = rename_through_a_removed_address(&app).await;
    app.edit_entry(entry, |entry| {
        entry["affected"]
            .as_object_mut()
            .unwrap()
            .remove("address_identity")
            .unwrap();
    });
    for statement in [
        "UPDATE article_addresses SET slug = 'removed-491701234567'",
        "UPDATE articles SET slug = 'removed-491701234567'",
    ] {
        app.without_triggers(statement).await;
    }

    let report = app.replay("admin_absent").await;

    assert!(report.entries[0].addresses_unidentified);
    let resolved = app.resolves("en:removed-491701234567").await;
    assert_eq!(resolved, StatusCode::NOT_FOUND);
    assert_moved_to_a_neutral_address(&app, &article).await;
    assert!(app.replay("admin_absent").await.entries.is_empty());
}

#[sqlx::test(migrations = "../migrations")]
async fn finds_a_present_address_for_an_entry_without_a_recorded_identity(pool: PgPool) {
    let app = TestApp::new(pool);
    let renamed = redact_the_former_address(&app).await;
    app.edit_entry(renamed.entry, |entry| {
        let affected = entry["affected"].as_object_mut().unwrap();
        affected.remove("address_identity").unwrap();
        affected.remove("address_keys").unwrap();
    });
    app.restore(true).await;

    let report = app.replay("admin_address").await;

    assert_eq!(report.entries[0].addresses, 1);
    assert_eq!(report.entries[0].missing_addresses, 0);
    assert!(!report.entries[0].addresses_unidentified);
    assert_moved_to_a_neutral_address(&app, &renamed.article).await;
}
