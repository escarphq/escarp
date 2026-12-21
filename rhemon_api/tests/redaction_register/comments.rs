// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    body::Bytes,
    http::{Method, StatusCode},
};
use rhemon_api::redactions::{
    EntryKind, EntryRef, RegisterCheckError, ReplayError, check_outstanding_removals,
    deliver_due_entries,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::{ApiResponse, SECRET, Session, TestApp};

const RESTRICT_VIOLATION: &str = "23001";
const OCCURRED_AT: &str = "2099-01-01T00:00:00.000000Z";

struct Discussion {
    admin: Session,
    author: Session,
    article: String,
}

fn event_entry(id: Uuid) -> EntryRef {
    EntryRef {
        kind: EntryKind::CommentRemoval,
        id,
    }
}

fn removal_path(comment: Uuid) -> String {
    format!("/api/v1/comments/{comment}/removal")
}

fn is_unknown(result: Result<(), RegisterCheckError>, expected: usize) -> bool {
    matches!(result, Err(RegisterCheckError::UnknownEntries { count, .. }) if count == expected)
}

impl TestApp {
    async fn start_discussion(&self) -> Discussion {
        let admin = self.sign_in_administrator("operator").await;
        let author = self.sign_in("commenter").await;
        self.initialize_register("operator").await;
        let created = self.create_article(&admin, "maps", "Public text.").await;
        Discussion {
            admin,
            author,
            article: created.body["id"].as_str().unwrap().to_owned(),
        }
    }

    async fn write_comment(&self, discussion: &Discussion, id: Uuid) -> ApiResponse {
        let body = json!([
            { "type": "paragraph", "content": [{ "type": "text", "text": SECRET }] }
        ]);
        self.send(
            Method::POST,
            &format!(
                "/api/v1/articles/{}/discussion/comments",
                discussion.article
            ),
            Some(&discussion.author),
            Some(&json!({ "id": id, "body": body })),
        )
        .await
    }

    async fn comment(&self, discussion: &Discussion) -> Uuid {
        let id = Uuid::now_v7();
        let response = self.write_comment(discussion, id).await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
        id
    }

    async fn delete_comment(&self, discussion: &Discussion, comment: Uuid) {
        let path = format!("/api/v1/comments/{comment}");
        let response = self
            .send(Method::DELETE, &path, Some(&discussion.author), None)
            .await;
        assert_eq!(response.status, StatusCode::NO_CONTENT, "{}", response.body);
    }

    async fn remove_comment(&self, discussion: &Discussion, comment: Uuid, erase: bool) {
        let body = json!({ "erase": erase });
        let response = self
            .send(
                Method::POST,
                &removal_path(comment),
                Some(&discussion.admin),
                Some(&body),
            )
            .await;
        assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    }

    async fn show_comment_again(&self, discussion: &Discussion, comment: Uuid) {
        let path = removal_path(comment);
        let response = self
            .send(Method::DELETE, &path, Some(&discussion.admin), None)
            .await;
        assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    }

    async fn comment_state(&self, comment: Uuid) -> (Option<String>, bool) {
        sqlx::query_as("SELECT deletion, body IS NOT NULL FROM article_comments WHERE id = $1")
            .bind(comment)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn assert_state(&self, comment: Uuid, deletion: Option<&str>, has_body: bool) {
        assert_eq!(
            self.comment_state(comment).await,
            (deletion.map(str::to_owned), has_body)
        );
        let public = self
            .send(
                Method::GET,
                &format!("/api/v1/comments/{comment}"),
                None,
                None,
            )
            .await;
        assert_eq!(public.status, StatusCode::OK);
        assert_eq!(public.body["deleted"], json!(deletion));
        assert_eq!(
            public.body.to_string().contains(SECRET),
            deletion.is_none(),
            "{}",
            public.body
        );
    }

    async fn events_of(&self, comment: Uuid) -> Vec<(Uuid, i64, String)> {
        sqlx::query_as(
            "SELECT id, sequence, state FROM comment_removal_events
             WHERE comment_id = $1 ORDER BY sequence",
        )
        .bind(comment)
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }

    async fn last_event(&self, comment: Uuid) -> Uuid {
        self.events_of(comment).await.last().unwrap().0
    }

    async fn stored_entry(&self, id: Uuid) -> Value {
        let bytes = self.register.read_entry(event_entry(id)).await.unwrap();
        serde_json::from_slice(&bytes.unwrap()).unwrap()
    }

    async fn retry_delivery(&self) -> usize {
        sqlx::query("UPDATE redaction_register_outbox SET available_at = now()")
            .execute(&self.pool)
            .await
            .unwrap();
        deliver_due_entries(&self.pool, &self.register)
            .await
            .unwrap()
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn replays_every_kind_of_comment_removal_after_a_restore(pool: PgPool) {
    let app = TestApp::new(pool);
    let discussion = app.start_discussion().await;
    let deleted = app.comment(&discussion).await;
    let hidden = app.comment(&discussion).await;
    let erased = app.comment(&discussion).await;
    let erased_later = app.comment(&discussion).await;
    let untouched = app.comment(&discussion).await;
    app.snapshot().await;

    app.delete_comment(&discussion, deleted).await;
    app.remove_comment(&discussion, hidden, false).await;
    app.remove_comment(&discussion, erased, true).await;
    app.remove_comment(&discussion, erased_later, false).await;
    app.delete_comment(&discussion, erased_later).await;
    app.delete_comment(&discussion, erased_later).await;
    app.check().await.unwrap();
    let hidden_event = app.last_event(hidden).await;
    let hidden_at: String = sqlx::query_scalar(
        "SELECT to_char(deleted_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')
         FROM article_comments WHERE id = $1",
    )
    .bind(hidden)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        app.stored_entry(hidden_event).await,
        json!({
            "kind": "comment_removal",
            "version": 1,
            "id": hidden_event,
            "comment_id": hidden,
            "sequence": 1,
            "state": "hidden",
            "deletion": "moderator",
            "occurred_at": hidden_at
        })
    );
    let sequences: Vec<(i64, String)> = app
        .events_of(erased_later)
        .await
        .into_iter()
        .map(|(_, sequence, state)| (sequence, state))
        .collect();
    assert_eq!(
        sequences,
        [(1, "hidden".to_owned()), (2, "erased".to_owned())]
    );

    app.restore(true).await;
    app.assert_state(deleted, None, true).await;
    assert!(is_unknown(app.check().await, 5));

    let report = app.replay("operator").await;

    assert_eq!(report.entries.len(), 5);
    assert!(
        report
            .to_string()
            .contains(&format!("replayed comment_removal {hidden_event}"))
    );
    app.assert_state(deleted, Some("author"), false).await;
    app.assert_state(hidden, Some("moderator"), true).await;
    app.assert_state(erased, Some("moderator"), false).await;
    app.assert_state(erased_later, Some("moderator"), false)
        .await;
    app.assert_state(untouched, None, true).await;
    let restored_time: bool = sqlx::query_scalar(
        "SELECT deleted_at = $2::timestamptz FROM article_comments WHERE id = $1",
    )
    .bind(hidden)
    .bind(&hidden_at)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert!(restored_time);
    app.check().await.unwrap();
    check_outstanding_removals(&app.pool).await.unwrap();

    let audit: Vec<Value> = sqlx::query_scalar(
        "SELECT details FROM audit_log_entries
         WHERE action = 'comment.removed' AND details ->> 'source' = 'command_line'",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(audit.len(), 5);
    assert!(!json!(audit).to_string().contains(SECRET));
    assert_eq!(app.count("redaction_register_outbox").await, 0);
    assert!(app.replay("operator").await.entries.is_empty());
    app.show_comment_again(&discussion, hidden).await;
    app.assert_state(hidden, None, true).await;
    assert_eq!(app.events_of(hidden).await.len(), 2);
    app.check().await.unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_comments_visible_that_were_shown_again(pool: PgPool) {
    let app = TestApp::new(pool);
    let discussion = app.start_discussion().await;
    let hidden_in_backup = app.comment(&discussion).await;
    let visible_in_backup = app.comment(&discussion).await;
    let hidden_again = app.comment(&discussion).await;
    app.remove_comment(&discussion, hidden_in_backup, false)
        .await;
    app.snapshot().await;
    app.show_comment_again(&discussion, hidden_in_backup).await;
    app.show_comment_again(&discussion, hidden_in_backup).await;
    app.remove_comment(&discussion, visible_in_backup, false)
        .await;
    app.show_comment_again(&discussion, visible_in_backup).await;
    app.remove_comment(&discussion, hidden_again, false).await;
    app.show_comment_again(&discussion, hidden_again).await;
    app.remove_comment(&discussion, hidden_again, false).await;

    app.restore(true).await;
    app.assert_state(hidden_in_backup, Some("moderator"), true)
        .await;
    assert!(is_unknown(app.check().await, 6));

    assert_eq!(app.replay("operator").await.entries.len(), 6);

    app.assert_state(hidden_in_backup, None, true).await;
    app.assert_state(visible_in_backup, None, true).await;
    app.assert_state(hidden_again, Some("moderator"), true)
        .await;
    app.check().await.unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn a_missing_or_contradicting_event_never_shows_a_removed_comment(pool: PgPool) {
    let app = TestApp::new(pool);
    let discussion = app.start_discussion().await;
    let lost = app.comment(&discussion).await;
    let erased = app.comment(&discussion).await;
    let ambiguous = app.comment(&discussion).await;
    app.snapshot().await;
    app.remove_comment(&discussion, lost, false).await;
    app.show_comment_again(&discussion, lost).await;
    app.delete_comment(&discussion, erased).await;
    app.remove_comment(&discussion, ambiguous, false).await;
    let lost_event = app.last_event(lost).await;
    std::fs::remove_file(app.register_file(&format!("comment-removal-{lost_event}.json"))).unwrap();
    for (comment, sequence) in [(erased, 9), (ambiguous, 1)] {
        let id = Uuid::now_v7();
        let entry = json!({
            "kind": "comment_removal",
            "version": 1,
            "id": id,
            "comment_id": comment,
            "sequence": sequence,
            "state": "visible",
            "occurred_at": OCCURRED_AT
        });
        app.register
            .put_entry(event_entry(id), Bytes::from(entry.to_string()))
            .await
            .unwrap();
    }
    app.restore(true).await;

    app.replay("operator").await;

    app.assert_state(lost, Some("moderator"), true).await;
    app.assert_state(erased, Some("author"), false).await;
    app.assert_state(ambiguous, Some("moderator"), true).await;
    app.check().await.unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn an_identifier_removed_before_the_restore_cannot_be_used_again(pool: PgPool) {
    let app = TestApp::new(pool);
    let discussion = app.start_discussion().await;
    app.snapshot().await;
    let comment = app.comment(&discussion).await;
    app.remove_comment(&discussion, comment, false).await;

    app.restore(true).await;
    assert_eq!(app.count("article_comments").await, 0);
    assert!(is_unknown(app.check().await, 1));
    assert_eq!(app.replay("operator").await.entries.len(), 1);

    app.check().await.unwrap();
    check_outstanding_removals(&app.pool).await.unwrap();
    let repeated = app.write_comment(&discussion, comment).await;
    assert_eq!(repeated.status, StatusCode::CONFLICT, "{}", repeated.body);
    assert_eq!(repeated.error_code(), "comment_conflict");
    assert_eq!(app.count("article_comments").await, 0);
    assert!(app.replay("operator").await.entries.is_empty());
    app.comment(&discussion).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn retries_a_comment_removal_whose_delivery_failed(pool: PgPool) {
    let app = TestApp::new(pool);
    let discussion = app.start_discussion().await;
    let comment = app.comment(&discussion).await;
    app.snapshot().await;
    let directory = app.register_file("");
    let moved = app.register_directory.path().join("moved");
    std::fs::rename(&directory, &moved).unwrap();
    std::fs::write(app.register_directory.path().join("redaction-register"), "").unwrap();

    app.delete_comment(&discussion, comment).await;

    app.assert_state(comment, Some("author"), false).await;
    let event = app.last_event(comment).await;
    assert!(!app.written("comment_removal", event).await);
    std::fs::remove_file(app.register_directory.path().join("redaction-register")).unwrap();
    std::fs::rename(&moved, &directory).unwrap();
    app.check().await.unwrap();
    assert_eq!(app.retry_delivery().await, 1);
    assert!(app.written("comment_removal", event).await);
    app.check().await.unwrap();

    app.restore(true).await;
    app.replay("operator").await;
    app.assert_state(comment, Some("author"), false).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_the_instance_closed_until_a_comment_removal_took_effect(pool: PgPool) {
    let app = TestApp::new(pool);
    let discussion = app.start_discussion().await;
    let comment = app.comment(&discussion).await;
    app.snapshot().await;
    app.remove_comment(&discussion, comment, true).await;
    let event = app.last_event(comment).await;
    app.restore(true).await;
    for statement in [
        "CREATE FUNCTION ignore_comment_update() RETURNS trigger LANGUAGE plpgsql AS
         'BEGIN RETURN OLD; END'",
        "CREATE TRIGGER zz_ignore_update BEFORE UPDATE ON article_comments
         FOR EACH ROW EXECUTE FUNCTION ignore_comment_update()",
    ] {
        sqlx::query(statement).execute(&app.pool).await.unwrap();
    }

    let error = app.try_replay(Some("operator")).await.err().unwrap();

    assert!(matches!(error, ReplayError::Outstanding(_)));
    assert!(is_unknown(app.check().await, 1));
    let blocked = check_outstanding_removals(&app.pool).await.unwrap_err();
    assert!(
        blocked
            .to_string()
            .contains(&format!("comment_removal {event}: comment")),
        "{blocked}"
    );
    sqlx::query("DROP TRIGGER zz_ignore_update ON article_comments")
        .execute(&app.pool)
        .await
        .unwrap();
    app.replay("operator").await;
    app.assert_state(comment, Some("moderator"), false).await;
    check_outstanding_removals(&app.pool).await.unwrap();

    app.without_triggers(
        "UPDATE article_comments AS c
         SET body = b.body, deletion = b.deletion, deleted_at = b.deleted_at
         FROM bak_article_comments AS b WHERE b.id = c.id",
    )
    .await;
    let repaired = app.replay("operator").await;
    assert_eq!(repaired.entries.len(), 1);
    assert!(repaired.entries[0].is_repeated);
    app.assert_state(comment, Some("moderator"), false).await;
}

#[sqlx::test(migrations = "../migrations")]
async fn comment_removal_events_are_immutable(pool: PgPool) {
    let app = TestApp::new(pool);
    let discussion = app.start_discussion().await;
    let comment = app.comment(&discussion).await;
    app.remove_comment(&discussion, comment, false).await;

    for statement in [
        "UPDATE comment_removal_events SET state = 'visible', deletion = NULL",
        "DELETE FROM comment_removal_events",
        "TRUNCATE comment_removal_events",
    ] {
        let error = sqlx::query(statement).execute(&app.pool).await.unwrap_err();
        assert_eq!(
            error.as_database_error().unwrap().code().as_deref(),
            Some(RESTRICT_VIOLATION),
            "{statement}"
        );
    }
}
