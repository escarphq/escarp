// SPDX-License-Identifier: AGPL-3.0-only

use axum::http::{Method, StatusCode};
use rhemon_api::redactions::{RegisterCheckError, ReplayError, check_outstanding_removals};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    HEADING, INTRO, PARAGRAPH, SECRET, Session, TestApp, profile_document, profile_fixture,
    profile_request, request,
    support::{Part, Story},
};

const UNDO_REVISIONS: &str = "UPDATE article_revisions AS r SET document = b.document,
         summary = b.summary, summary_redacted = b.summary_redacted, redacted_at = b.redacted_at
     FROM bak_article_revisions AS b WHERE b.id = r.id";
const UNDO_PROFILES: &str = "UPDATE profiles AS p SET biography = b.biography,
         display_name = b.display_name, updated_at = b.updated_at
     FROM bak_profiles AS b WHERE b.identity_id = p.identity_id";
const UNDO_PROFILE_DOCUMENTS: &str = "UPDATE profile_documents AS d SET document = b.document,
         visibility = b.visibility, published_at = b.published_at,
         visibility_changed_at = b.visibility_changed_at
     FROM bak_profile_documents AS b WHERE b.identity_id = d.identity_id";

impl TestApp {
    async fn redacted_story(&self, name: &str) -> (Story, Uuid) {
        let mut story = self.start_story(name).await;
        self.retell(&mut story, "two").await;
        self.retell(&mut story, "three").await;
        self.snapshot().await;
        let id = self
            .redact_story(&mut story, &[0, 1], &[Part::Alpha], &[0])
            .await;
        (story, id)
    }

    async fn run_statement(&self, statement: &'static str) {
        sqlx::query(statement).execute(&self.pool).await.unwrap();
    }

    async fn ignore_revision_updates(&self) {
        self.run_statement(
            "CREATE OR REPLACE FUNCTION ignore_update() RETURNS trigger LANGUAGE plpgsql AS
             'BEGIN RETURN OLD; END'",
        )
        .await;
        self.run_statement(
            "CREATE TRIGGER zz_ignore_update BEFORE UPDATE ON article_revisions
             FOR EACH ROW EXECUTE FUNCTION ignore_update()",
        )
        .await;
    }

    async fn accept_revision_updates(&self) {
        self.run_statement("DROP TRIGGER zz_ignore_update ON article_revisions")
            .await;
    }

    async fn blocked_start(&self) -> String {
        check_outstanding_removals(&self.pool)
            .await
            .unwrap_err()
            .to_string()
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_an_entry_unknown_until_its_removal_took_effect(pool: PgPool) {
    let app = TestApp::new(pool);
    let (story, id) = app.redacted_story("ineffective").await;
    app.restore(true).await;
    app.ignore_revision_updates().await;

    let error = app
        .try_replay(Some("admin_ineffective"))
        .await
        .err()
        .unwrap();

    let ReplayError::Outstanding(outstanding) = &error else {
        panic!("unexpected error: {error}");
    };
    assert_eq!(outstanding.0.len(), 1);
    assert_eq!(outstanding.0[0].entry.id, id);
    let codes: Vec<&str> = outstanding.0[0].codes.iter().copied().collect();
    assert_eq!(codes, ["element", "summary"]);
    let message = error.to_string();
    assert!(message.contains(&format!("redaction {id}: element, summary")));
    assert!(!message.contains("onealpha"));
    assert_eq!(app.count("redactions").await, 0);
    assert!(matches!(
        app.check().await,
        Err(RegisterCheckError::UnknownEntries { count: 1, .. })
    ));
    let blocked = app.blocked_start().await;
    assert!(blocked.starts_with("redaction_replay_incomplete"));
    assert!(blocked.contains(&id.to_string()));

    app.accept_revision_updates().await;
    let report = app.replay("admin_ineffective").await;
    app.assert_story_removed(&story, &report).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn repeats_a_known_entry_whose_removal_was_undone(pool: PgPool) {
    let app = TestApp::new(pool);
    let (story, id) = app.redacted_story("undone").await;
    app.without_triggers(UNDO_REVISIONS).await;
    app.check().await.unwrap();

    let report = app.replay("admin_undone").await;

    assert_eq!(report.entries.len(), 1);
    assert!(report.entries[0].is_repeated);
    let output = report.to_string();
    assert!(
        output.contains(&format!(
            "repeated redaction {id} because it was outstanding"
        )),
        "{output}"
    );
    assert!(output.contains("verified 1 register entries"), "{output}");
    app.assert_story_removed(&story, &report).await;

    app.without_triggers(UNDO_REVISIONS).await;
    app.ignore_revision_updates().await;
    let error = app.try_replay(Some("admin_undone")).await.err().unwrap();
    assert!(matches!(error, ReplayError::Outstanding(_)), "{error}");
    app.check().await.unwrap();
    assert!(app.blocked_start().await.contains(&id.to_string()));

    app.accept_revision_updates().await;
    let report = app.replay("admin_undone").await;
    app.assert_story_removed(&story, &report).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_the_start_blocked_after_an_interrupted_run(pool: PgPool) {
    let app = TestApp::new(pool);
    let (story, id) = app.redacted_story("interrupted").await;
    app.restore(true).await;
    let path = app.register_file(&format!("{id}.json"));
    let valid = std::fs::read(&path).unwrap();
    app.edit_entry(id, |entry| entry["subject"]["type"] = json!("community"));

    let error = app
        .try_replay(Some("admin_interrupted"))
        .await
        .err()
        .unwrap();

    assert!(
        matches!(error, ReplayError::UnsupportedSubject { .. }),
        "{error}"
    );
    assert!(app.check().await.is_err());
    assert!(app.blocked_start().await.contains("unfinished"));

    std::fs::write(&path, valid).unwrap();
    let report = app.replay("admin_interrupted").await;
    app.assert_story_removed(&story, &report).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn removes_restored_media_and_addresses_of_known_entries_again(pool: PgPool) {
    let app = TestApp::new(pool);
    let admin = app.sign_in_administrator("admin_known").await;
    let created = app.create_article(&admin, "jane-secret", "Text.").await;
    let article = created.body["id"].as_str().unwrap().to_owned();
    app.initialize_register("admin_known").await;
    app.rename(&admin, &article, "jane-secret", "neutral-name")
        .await;
    let media = app.insert_media(&admin, "ready").await;
    let address = app.address_id(&article, "en", "jane-secret").await;
    app.snapshot().await;
    let targets = json!({ "addresses": [address], "media": [media] });
    let executed = app
        .execute(&admin, &request(Uuid::now_v7(), &article, &targets))
        .await;
    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    for table in ["article_addresses", "article_address_changes"] {
        app.without_triggers(&format!("DELETE FROM {table}")).await;
        app.without_triggers(&format!("INSERT INTO {table} SELECT * FROM bak_{table}"))
            .await;
    }
    app.without_triggers(
        "UPDATE media SET status = 'ready', removal_reason = NULL, removed_at = NULL",
    )
    .await;
    assert_eq!(app.resolves("en:jane-secret").await, StatusCode::OK);

    app.replay("admin_known").await;

    assert_eq!(app.media_status(media).await.0, "removed");
    app.assert_removed(&article, &["jane-secret".to_owned()])
        .await;
    assert_eq!(app.resolves("en:jane-secret").await, StatusCode::NOT_FOUND);
    assert_eq!(app.resolves("en:neutral-name").await, StatusCode::OK);
    check_outstanding_removals(&app.pool).await.unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn repeats_profile_resets_and_withdrawals_that_were_undone(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner) = profile_fixture(&app).await;
    app.execute(&admin, &profile_request(Uuid::now_v7())).await;
    app.without_triggers(UNDO_PROFILES).await;
    app.without_triggers(UNDO_PROFILE_DOCUMENTS).await;

    let report = app.replay("admin_profile").await;

    assert_eq!(report.entries.len(), 1);
    assert!(report.entries[0].is_repeated);
    let (biography, display_name, visibility, document) = app.profile_state(&owner).await;
    assert_eq!((biography.as_str(), display_name.as_str()), ("", "jane"));
    assert_eq!(visibility, "private");
    assert!(!document.to_string().contains("Secret"));
}

async fn show_document(app: &TestApp, owner: &Session) {
    let response = app
        .send(
            Method::PUT,
            "/api/v1/account/profile/document/visibility",
            Some(owner),
            Some(&json!({ "visibility": "public" })),
        )
        .await;
    assert!(response.status.is_success(), "{}", response.body);
}

async fn publish_again(app: &TestApp, owner: &Session, document: &Value) {
    let base: Uuid =
        sqlx::query_scalar("SELECT revision_id FROM profile_documents WHERE identity_id = $1")
            .bind(owner.user_id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    let created = app
        .send(
            Method::POST,
            "/api/v1/drafts",
            Some(owner),
            Some(&json!({ "kind": "profile", "base_revision_id": base, "document": document })),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let draft = created.body["draft"]["id"].as_str().unwrap();
    let published = app
        .send(
            Method::POST,
            &format!("/api/v1/drafts/{draft}/publish"),
            Some(owner),
            Some(&json!({ "version": 1 })),
        )
        .await;
    assert_eq!(published.status, StatusCode::OK, "{}", published.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn accepts_what_an_owner_wrote_and_published_after_the_removal(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner) = profile_fixture(&app).await;
    app.execute(&admin, &profile_request(Uuid::now_v7())).await;
    let version: i64 = sqlx::query_scalar("SELECT version FROM profiles WHERE identity_id = $1")
        .bind(owner.user_id)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let edited = app
        .send(
            Method::PATCH,
            "/api/v1/account/profile",
            Some(&owner),
            Some(&json!({
                "display_name": "Jane again",
                "biography": "A new biography.",
                "version": version
            })),
        )
        .await;
    assert!(edited.status.is_success(), "{}", edited.body);
    show_document(&app, &owner).await;
    let shown = app.profile_state(&owner).await;
    assert_eq!(shown.2, "public");

    assert!(app.replay("admin_profile").await.entries.is_empty());
    assert_eq!(app.profile_state(&owner).await, shown);

    let mut rewritten = shown.3.clone();
    for node in rewritten["nodes"].as_object_mut().unwrap().values_mut() {
        if node["type"] == "text" {
            node["blocks"][0]["content"] = json!([{ "type": "text", "text": "New text." }]);
        }
    }
    publish_again(&app, &owner, &rewritten).await;
    let published = app.profile_state(&owner).await;
    assert!(published.3.to_string().contains("New text."));

    assert!(app.replay("admin_profile").await.entries.is_empty());
    assert_eq!(app.profile_state(&owner).await, published);

    app.restore(false).await;
    app.replay("admin_profile").await;
    let replayed = app.profile_state(&owner).await;
    assert_eq!(replayed.2, "private");
    assert!(!replayed.3.to_string().contains(SECRET));
}

#[sqlx::test(migrations = "../migrations")]
async fn rewrites_a_profile_draft_when_the_document_holds_no_target(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner) = profile_fixture(&app).await;
    app.execute(&admin, &profile_request(Uuid::now_v7())).await;
    app.restore(false).await;
    let clean = profile_document("Jane", "Clean text.")
        .to_string()
        .replace(PARAGRAPH, &Uuid::now_v7().to_string());
    sqlx::query("UPDATE profile_documents SET document = $2::jsonb WHERE identity_id = $1")
        .bind(owner.user_id)
        .bind(clean)
        .execute(&app.pool)
        .await
        .unwrap();
    let created = app
        .send(
            Method::POST,
            "/api/v1/drafts",
            Some(&owner),
            Some(&json!({
                "kind": "profile",
                "document": profile_document("Jane", SECRET)
            })),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);

    let report = app.replay("admin_profile").await;

    assert_eq!(report.entries[0].redacted, 0, "{report}");
    assert_eq!(report.entries[0].drafts, 1, "{report}");
    let draft = app.only_draft().await;
    assert!(!draft.contains(PARAGRAPH), "{draft}");
}

fn elements_request(id: Uuid, elements: &[&str]) -> Value {
    let mut request = profile_request(id);
    request["targets"] = json!({ "elements": elements });
    request
}

impl TestApp {
    async fn rename_restored_paragraph(&self, owner: &Session) {
        let renamed = profile_document("Jane", SECRET)
            .to_string()
            .replace(PARAGRAPH, &Uuid::now_v7().to_string());
        sqlx::query("UPDATE profile_documents SET document = $2::jsonb WHERE identity_id = $1")
            .bind(owner.user_id)
            .bind(renamed)
            .execute(&self.pool)
            .await
            .unwrap();
    }

    async fn last_replay_details(&self) -> Value {
        self.replay_audit_details().await.pop().unwrap()
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn withdraws_a_profile_document_that_holds_none_of_the_elements(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner) = profile_fixture(&app).await;
    let executed = app
        .execute(&admin, &elements_request(Uuid::now_v7(), &[PARAGRAPH]))
        .await;
    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
    app.restore(false).await;
    app.rename_restored_paragraph(&owner).await;

    let report = app.replay("admin_profile").await;

    assert_eq!(report.entries[0].unresolved, 1, "{report}");
    assert_eq!(report.entries[0].redacted, 0, "{report}");
    assert!(report.to_string().contains("unresolved 1"), "{report}");
    let withdrawn = app.profile_state(&owner).await;
    assert_eq!(withdrawn.2, "private");
    assert!(withdrawn.3.to_string().contains("Secret"));
    assert_eq!(withdrawn.0, SECRET);
    let details = app.last_replay_details().await;
    assert_eq!(details["document_unresolved"], true);
    assert_eq!(details["document_withdrawn"], true);
    assert!(app.replay("admin_profile").await.entries.is_empty());

    app.without_triggers("UPDATE profile_documents SET visibility = 'public'")
        .await;
    let repeated = app.replay("admin_profile").await;
    assert!(repeated.entries[0].is_repeated);
    assert_eq!(repeated.entries[0].unresolved, 1, "{repeated}");
    assert_eq!(app.profile_state(&owner).await.2, "private");

    let refused = app
        .send(
            Method::PUT,
            "/api/v1/account/profile/document/visibility",
            Some(&owner),
            Some(&json!({ "visibility": "public" })),
        )
        .await;
    assert_eq!(refused.status, StatusCode::CONFLICT, "{}", refused.body);
    assert_eq!(refused.error_code(), "redacted_content");
    assert_eq!(app.profile_state(&owner).await.2, "private");

    let rewritten = profile_document("Jane", "Written anew.")
        .to_string()
        .replace(PARAGRAPH, &Uuid::now_v7().to_string());
    publish_again(&app, &owner, &serde_json::from_str(&rewritten).unwrap()).await;
    show_document(&app, &owner).await;
    assert!(app.replay("admin_profile").await.entries.is_empty());
    assert_eq!(app.profile_state(&owner).await.2, "public");
}

#[sqlx::test(migrations = "../migrations")]
async fn finds_a_profile_element_whose_earlier_removal_was_lost(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner) = profile_fixture(&app).await;
    let lost = Uuid::now_v7();
    let first = app
        .execute(&admin, &elements_request(lost, &[PARAGRAPH]))
        .await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.body);
    let current = app.profile_state(&owner).await.3;
    let renamed = current["nodes"][INTRO]["blocks"][0]["id"].as_str().unwrap();
    let second = app
        .execute(
            &admin,
            &elements_request(Uuid::now_v7(), &[HEADING, renamed]),
        )
        .await;
    assert_eq!(second.status, StatusCode::CREATED, "{}", second.body);
    app.restore(false).await;
    std::fs::remove_file(app.register_file(&format!("{lost}.json"))).unwrap();

    let report = app.replay("admin_profile").await;

    assert_eq!(report.entries.len(), 1, "{report}");
    assert_eq!(report.entries[0].unresolved, 0, "{report}");
    let document = app.profile_state(&owner).await.3.to_string();
    assert!(!document.contains(SECRET), "{document}");
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_a_profile_document_public_that_already_lost_the_elements(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner) = profile_fixture(&app).await;
    let first = Uuid::now_v7();
    let executed = app
        .execute(&admin, &elements_request(first, &[INTRO]))
        .await;
    assert_eq!(executed.status, StatusCode::CREATED, "{}", executed.body);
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

    assert_eq!(report.entries.len(), 1);
    assert_eq!(report.entries[0].unresolved, 0, "{report}");
    let state = app.profile_state(&owner).await;
    assert_eq!(state.2, "public");
    assert!(!state.3.to_string().contains("Secret"));
}

#[sqlx::test(migrations = "../migrations")]
async fn repeats_only_the_outstanding_parts_of_a_profile_entry(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner) = profile_fixture(&app).await;
    app.execute(&admin, &profile_request(Uuid::now_v7())).await;
    let version: i64 = sqlx::query_scalar("SELECT version FROM profiles WHERE identity_id = $1")
        .bind(owner.user_id)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let edited = app
        .send(
            Method::PATCH,
            "/api/v1/account/profile",
            Some(&owner),
            Some(&json!({
                "display_name": "Jane again",
                "biography": "A new biography.",
                "version": version
            })),
        )
        .await;
    assert!(edited.status.is_success(), "{}", edited.body);
    app.without_triggers(UNDO_PROFILE_DOCUMENTS).await;

    let report = app.replay("admin_profile").await;

    assert!(report.entries[0].is_repeated, "{report}");
    assert_eq!(report.entries[0].redacted, 1, "{report}");
    let state = app.profile_state(&owner).await;
    assert_eq!(state.0, "A new biography.");
    assert_eq!(state.1, "Jane again");
    assert_eq!(state.2, "private");
    assert!(!state.3.to_string().contains("Secret"));
    let details = app.last_replay_details().await;
    assert_eq!(details["biography_reset"], false);
    assert_eq!(details["display_name_reset"], false);
    assert_eq!(details["document_redacted"], true);

    assert!(app.replay("admin_profile").await.entries.is_empty());
    assert_eq!(app.profile_state(&owner).await, state);
}

#[sqlx::test(migrations = "../migrations")]
async fn repeats_a_biography_reset_without_touching_the_document(pool: PgPool) {
    let app = TestApp::new(pool);
    let (admin, owner) = profile_fixture(&app).await;
    app.execute(&admin, &profile_request(Uuid::now_v7())).await;
    show_document(&app, &owner).await;
    let document = app.stored_profile_document(&owner).await;
    app.without_triggers(UNDO_PROFILES).await;

    let report = app.replay("admin_profile").await;

    assert!(report.entries[0].is_repeated, "{report}");
    assert_eq!(app.profile_state(&owner).await.0, "");
    assert_eq!(app.stored_profile_document(&owner).await, document);
    assert!(app.replay("admin_profile").await.entries.is_empty());
    assert_eq!(app.stored_profile_document(&owner).await, document);
}

impl TestApp {
    async fn stored_profile_document(&self, owner: &Session) -> (Uuid, String, Value) {
        sqlx::query_as(
            "SELECT revision_id, visibility, document FROM profile_documents
             WHERE identity_id = $1",
        )
        .bind(owner.user_id)
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }

    async fn while_profile_is_locked<T>(
        &self,
        owner: &Session,
        action: impl Future<Output = T>,
    ) -> (T, String) {
        let mut lock = self.pool.begin().await.unwrap();
        sqlx::query("SELECT 1 FROM profiles WHERE identity_id = $1 FOR UPDATE")
            .bind(owner.user_id)
            .execute(&mut *lock)
            .await
            .unwrap();
        let release = async {
            loop {
                let is_waiting: bool = sqlx::query_scalar(
                    "SELECT EXISTS (
                         SELECT 1 FROM pg_stat_activity
                         WHERE datname = current_database() AND wait_event_type = 'Lock')",
                )
                .fetch_one(&self.pool)
                .await
                .unwrap();
                if is_waiting {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
            let released: String = sqlx::query_scalar("SELECT clock_timestamp()::text")
                .fetch_one(&mut *lock)
                .await
                .unwrap();
            lock.commit().await.unwrap();
            released
        };
        tokio::join!(action, release)
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn dates_profile_changes_after_the_lock_they_waited_for(pool: PgPool) {
    let app = TestApp::new(pool);
    let (_, owner) = profile_fixture(&app).await;
    let document = profile_document("Jane", "Later text.");

    let ((), released) = app
        .while_profile_is_locked(&owner, publish_again(&app, &owner, &document))
        .await;

    let is_later: (bool, bool) = sqlx::query_as(
        "SELECT published_at > $2::timestamptz, visibility_changed_at = published_at
         FROM profile_documents WHERE identity_id = $1",
    )
    .bind(owner.user_id)
    .bind(released)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(is_later, (true, true));

    let version: i64 = sqlx::query_scalar("SELECT version FROM profiles WHERE identity_id = $1")
        .bind(owner.user_id)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let changes = json!({ "biography": "Later biography.", "version": version });
    let edit = app.send(
        Method::PATCH,
        "/api/v1/account/profile",
        Some(&owner),
        Some(&changes),
    );
    let (edited, released) = app.while_profile_is_locked(&owner, edit).await;
    assert!(edited.status.is_success(), "{}", edited.body);
    let is_later: bool = sqlx::query_scalar(
        "SELECT updated_at > $2::timestamptz FROM profiles WHERE identity_id = $1",
    )
    .bind(owner.user_id)
    .bind(released)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert!(is_later);
}
