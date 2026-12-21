// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

#[path = "common/migrations.rs"]
mod migrations;

use std::{
    fs::{self, File},
    path::Path,
    time::{Duration, SystemTime},
};

use axum::body::Bytes;
use migrations::{apply_all_migrations, apply_migrations_before};
use rhemon_api::{
    config::{
        RedactionRegisterConfig, RedactionRegisterLocation, RedactionRegisterS3Config,
        S3StorageConfig,
    },
    document_reads::DocumentReads,
    redactions::{
        EntryKind, EntryRef, InitRegisterError, RedactionRegister, RegisterCheckError,
        RegisterError, RegisterSetupError, ReplayError, check_redaction_case,
        check_redaction_register, compare_redaction_register, deliver_due_entries, deliver_entries,
        init_redaction_register, reapply_redactions, register_unregistered_removals,
    },
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const COMMENT_REMOVALS_MIGRATION: i64 = 20_261_222_110_100;
const RETENTION: Duration = Duration::from_secs(30 * 24 * 60 * 60);

fn register_in(directory: &Path) -> RedactionRegister {
    RedactionRegister::local(directory, RETENTION).unwrap()
}

fn media_removal(id: Uuid) -> EntryRef {
    EntryRef {
        kind: EntryKind::MediaRemoval,
        id,
    }
}

fn media_removal_file(directory: &Path, id: Uuid) -> std::path::PathBuf {
    directory
        .join("redaction-register")
        .join(format!("media-removal-{id}.json"))
}

async fn insert_identity(pool: &PgPool) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, 'user', $2)")
        .bind(id)
        .bind(format!("user{}", id.simple()))
        .execute(pool)
        .await
        .unwrap();
    id
}

async fn insert_removed_media(pool: &PgPool, owner: Uuid) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO media (id, owner_id, status, byte_size, removal_reason, removed_at)
         VALUES ($1, $2, 'removed', 0, 'privacy', now())",
    )
    .bind(id)
    .bind(owner)
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn insert_article(pool: &PgPool, author: Uuid) -> Uuid {
    let article = Uuid::now_v7();
    let revision = Uuid::now_v7();
    let mut transaction = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO articles (id, slug, language, title, head_revision_id)
         VALUES ($1, $2, 'en', 'Rhemon', $3)",
    )
    .bind(article)
    .bind(format!("rhemon-{}", article.simple()))
    .bind(revision)
    .execute(&mut *transaction)
    .await
    .unwrap();
    sqlx::query("INSERT INTO article_addresses (language, slug, article_id) SELECT language, slug, id FROM articles")
        .execute(&mut *transaction)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO article_revisions
             (id, article_id, author_identity_id, summary, schema_version, document)
         VALUES ($1, $2, $3, '', 1, '{}'::jsonb)",
    )
    .bind(revision)
    .bind(article)
    .bind(author)
    .execute(&mut *transaction)
    .await
    .unwrap();
    transaction.commit().await.unwrap();
    article
}

fn comment_removal(id: Uuid) -> EntryRef {
    EntryRef {
        kind: EntryKind::CommentRemoval,
        id,
    }
}

async fn insert_removed_comment(
    pool: &PgPool,
    article: Uuid,
    author: Uuid,
    body: Option<Value>,
) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO article_comments
             (id, article_id, author_identity_id, body, deletion, deleted_at)
         VALUES ($1, $2, $3, $4, CASE WHEN $4 IS NULL THEN 'author' ELSE 'moderator' END, now())",
    )
    .bind(id)
    .bind(article)
    .bind(author)
    .bind(body)
    .execute(pool)
    .await
    .unwrap();
    id
}

#[sqlx::test(migrations = false)]
async fn registers_comments_removed_before_the_event_table_existed(pool: PgPool) {
    apply_migrations_before(&pool, COMMENT_REMOVALS_MIGRATION).await;
    let author = insert_identity(&pool).await;
    let article = insert_article(&pool, author).await;
    let erased = insert_removed_comment(&pool, article, author, None).await;
    let hidden = insert_removed_comment(&pool, article, author, Some(json!([]))).await;
    apply_all_migrations(&pool).await;
    let directory = tempfile::tempdir().unwrap();
    let register = register_in(directory.path());

    let report = init_redaction_register(&pool, Some(&register), None, true)
        .await
        .unwrap();

    assert_eq!(report.media_removals_queued, 0);
    assert_eq!(report.comment_removals_queued, 2);
    assert_eq!(report.comment_removals_written, 2);
    assert!(
        report
            .to_string()
            .contains("2 comment removals queued, 2 written, 0 pending")
    );
    for (comment, state, deletion) in [
        (erased, "erased", "author"),
        (hidden, "hidden", "moderator"),
    ] {
        let event: Uuid =
            sqlx::query_scalar("SELECT id FROM comment_removal_events WHERE comment_id = $1")
                .bind(comment)
                .fetch_one(&pool)
                .await
                .unwrap();
        let bytes = register.read_entry(comment_removal(event)).await.unwrap();
        let entry: Value = serde_json::from_slice(&bytes.unwrap()).unwrap();
        assert_eq!(entry["comment_id"], json!(comment));
        assert_eq!(entry["sequence"], 1);
        assert_eq!(entry["state"], state);
        assert_eq!(entry["deletion"], deletion);
    }
    check_redaction_register(&pool, Some(&register))
        .await
        .unwrap();
    assert_eq!(
        register_unregistered_removals(&pool, &register)
            .await
            .unwrap(),
        0
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn a_malformed_comment_removal_stops_the_replay(pool: PgPool) {
    let valid = json!({
        "kind": "comment_removal",
        "version": 1,
        "comment_id": Uuid::now_v7(),
        "sequence": 1,
        "state": "hidden",
        "deletion": "moderator",
        "occurred_at": "2026-01-01T00:00:00.000000Z"
    });
    for (field, value) in [
        ("state", json!("shown")),
        ("sequence", json!(0)),
        ("deletion", json!("author")),
        ("version", json!(2)),
        ("kind", json!("media_removal")),
    ] {
        let directory = tempfile::tempdir().unwrap();
        let register = register_in(directory.path());
        let id = Uuid::now_v7();
        let mut entry = valid.clone();
        entry["id"] = json!(id);
        entry[field] = value;
        register.put_identity(Uuid::now_v7()).await.unwrap();
        register
            .put_entry(comment_removal(id), Bytes::from(entry.to_string()))
            .await
            .unwrap();

        let replayed = reapply_redactions(&pool, &register, &DocumentReads::default(), None).await;

        assert!(
            matches!(replayed, Err(ReplayError::Register(RegisterError::Malformed(found))) if found == id),
            "{field}"
        );
    }
}

async fn adopt_identity(pool: &PgPool, register: &RedactionRegister) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO redaction_register_identity (register_id) VALUES ($1)")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    register.put_identity(id).await.unwrap();
    id
}

#[test]
fn refuses_a_register_directory_that_does_not_exist() {
    let parent = tempfile::tempdir().unwrap();
    let missing = parent.path().join("not-mounted");

    let error = RedactionRegister::local(&missing, RETENTION).unwrap_err();

    assert!(matches!(error, RegisterSetupError::DirectoryMissing(_)));
    assert!(!missing.exists());
    let file = parent.path().join("file");
    fs::write(&file, b"x").unwrap();
    assert!(matches!(
        RedactionRegister::local(&file, RETENTION),
        Err(RegisterSetupError::DirectoryMissing(_))
    ));
}

#[tokio::test]
async fn refuses_objects_it_does_not_recognise() {
    let directory = tempfile::tempdir().unwrap();
    let register = register_in(directory.path());
    let id = Uuid::now_v7();
    register
        .put_entry(media_removal(id), Bytes::from_static(b"{}"))
        .await
        .unwrap();
    register.put_identity(Uuid::now_v7()).await.unwrap();
    assert_eq!(
        register.list_entries().await.unwrap(),
        vec![media_removal(id)]
    );

    let entries = directory.path().join("redaction-register");
    let unrecognised = [
        entries.join(format!("future-kind-{id}.json")),
        entries.join(format!("{}.json", id.to_string().to_uppercase())),
        entries.join(format!("media-removal-{id}.json.bak")),
        entries.join("nested").join(format!("{id}.json")),
        directory.path().join(format!("{id}.json")),
    ];
    for path in unrecognised {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"{}").unwrap();
        assert!(
            matches!(
                register.list_entries().await,
                Err(RegisterError::UnrecognisedObject(_))
            ),
            "{}",
            path.display()
        );
        fs::remove_file(&path).unwrap();
    }
    assert_eq!(register.list_entries().await.unwrap().len(), 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn blocks_a_start_on_an_empty_or_corrupt_entry_within_the_retention(pool: PgPool) {
    let directory = tempfile::tempdir().unwrap();
    let register = register_in(directory.path());
    adopt_identity(&pool, &register).await;
    let id = Uuid::now_v7();
    register
        .put_entry(media_removal(id), Bytes::new())
        .await
        .unwrap();

    assert!(matches!(
        check_redaction_register(&pool, Some(&register)).await,
        Err(RegisterCheckError::Corrupt(_))
    ));

    let path = media_removal_file(directory.path(), id);
    fs::write(&path, b"not json").unwrap();
    assert!(matches!(
        check_redaction_register(&pool, Some(&register)).await,
        Err(RegisterCheckError::Corrupt(_))
    ));

    let old = SystemTime::now() - RETENTION - Duration::from_secs(3600);
    File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(old)
        .unwrap();
    check_redaction_register(&pool, Some(&register))
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_initialization_even_in_local_development(pool: PgPool) {
    let directory = tempfile::tempdir().unwrap();
    let register = register_in(directory.path());

    assert!(matches!(
        check_redaction_register(&pool, Some(&register)).await,
        Err(RegisterCheckError::NotInitialized)
    ));
    let message = RegisterCheckError::NotInitialized.to_string();
    assert!(message.contains("configure the original takedown register"));
}

#[sqlx::test(migrations = "../migrations")]
async fn initialization_after_articles_needs_an_explicit_flag(pool: PgPool) {
    let directory = tempfile::tempdir().unwrap();
    let register = register_in(directory.path());
    let author = insert_identity(&pool).await;
    insert_article(&pool, author).await;

    assert!(matches!(
        init_redaction_register(&pool, Some(&register), None, false).await,
        Err(InitRegisterError::PreviousRegisterPossible)
    ));
    assert_eq!(register.read_identity().await.unwrap(), None);
    let identities: i64 = sqlx::query_scalar("SELECT count(*) FROM redaction_register_identity")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(identities, 0);

    let report = init_redaction_register(&pool, Some(&register), None, true)
        .await
        .unwrap();
    assert_eq!(
        register.read_identity().await.unwrap(),
        Some(report.register_id)
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn initialization_registers_media_removed_before_the_register_existed(pool: PgPool) {
    let directory = tempfile::tempdir().unwrap();
    let register = register_in(directory.path());
    let owner = insert_identity(&pool).await;
    let media = insert_removed_media(&pool, owner).await;

    let report = init_redaction_register(&pool, Some(&register), None, true)
        .await
        .unwrap();

    assert_eq!(report.media_removals_queued, 1);
    assert_eq!(report.media_removals_written, 1);
    assert!(
        report
            .to_string()
            .contains("1 removed media queued, 1 written, 0 pending")
    );
    let bytes = register
        .read_entry(media_removal(media))
        .await
        .unwrap()
        .unwrap();
    let entry: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(entry["kind"], "media_removal");
    assert_eq!(entry["id"], media.to_string());
    let stored: (bool, bool) = sqlx::query_as(
        "SELECT body IS NOT NULL, written_at IS NOT NULL FROM redaction_register_outbox
         WHERE kind = 'media_removal' AND entry_id = $1",
    )
    .bind(media)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(stored, (true, true));
    check_redaction_register(&pool, Some(&register))
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn delivery_writes_the_stored_body_and_stores_a_missing_one(pool: PgPool) {
    let directory = tempfile::tempdir().unwrap();
    let register = register_in(directory.path());
    let owner = insert_identity(&pool).await;
    let stored = insert_removed_media(&pool, owner).await;
    let missing = insert_removed_media(&pool, owner).await;
    let body = serde_json::to_vec(&json!({
        "kind": "media_removal",
        "version": 1,
        "id": stored,
        "removed_at": "2026-01-01T00:00:00.000000Z",
        "reason": "other",
    }))
    .unwrap();
    sqlx::query(
        "INSERT INTO redaction_register_outbox (entry_id, kind, body)
         VALUES ($1, 'media_removal', $2)",
    )
    .bind(stored)
    .bind(&body)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO redaction_register_outbox (entry_id, kind) VALUES ($1, 'media_removal')",
    )
    .bind(missing)
    .execute(&pool)
    .await
    .unwrap();

    assert_eq!(deliver_due_entries(&pool, &register).await.unwrap(), 2);

    let written = register
        .read_entry(media_removal(stored))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(written.as_ref(), body.as_slice());
    let built: Vec<u8> = sqlx::query_scalar(
        "SELECT body FROM redaction_register_outbox WHERE kind = 'media_removal' AND entry_id = $1",
    )
    .bind(missing)
    .fetch_one(&pool)
    .await
    .unwrap();
    let written = register
        .read_entry(media_removal(missing))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(written.as_ref(), built.as_slice());
}

#[sqlx::test(migrations = "../migrations")]
async fn a_stored_entry_body_cannot_be_replaced(pool: PgPool) {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO redaction_register_outbox (entry_id, kind, body)
         VALUES ($1, 'media_removal', '\\x01')",
    )
    .bind(id)
    .execute(&pool)
    .await
    .unwrap();

    let replaced = sqlx::query("UPDATE redaction_register_outbox SET body = '\\x02'")
        .execute(&pool)
        .await;

    assert!(replaced.is_err());
    sqlx::query("UPDATE redaction_register_outbox SET attempts = attempts + 1")
        .execute(&pool)
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn delivery_to_an_unreachable_register_stays_within_its_time_budget(pool: PgPool) {
    let owner = insert_identity(&pool).await;
    let media = insert_removed_media(&pool, owner).await;
    sqlx::query(
        "INSERT INTO redaction_register_outbox (entry_id, kind) VALUES ($1, 'media_removal')",
    )
    .bind(media)
    .execute(&pool)
    .await
    .unwrap();
    let register = RedactionRegister::from_config(&RedactionRegisterConfig {
        location: RedactionRegisterLocation::S3(RedactionRegisterS3Config {
            storage: S3StorageConfig {
                bucket: "register".to_owned(),
                region: "us-east-1".to_owned(),
                endpoint: Some("http://127.0.0.1:1".to_owned()),
                access_key_id: "access".to_owned(),
                secret_access_key: "secret".to_owned(),
                virtual_hosted_style: false,
            },
            prefix: String::new(),
        }),
        retention: RETENTION,
    })
    .unwrap();

    let started = std::time::Instant::now();
    let written = deliver_entries(&pool, &register, &[media]).await.unwrap();

    assert_eq!(written, 0);
    assert!(started.elapsed() < Duration::from_secs(30));
    let pending: bool =
        sqlx::query_scalar("SELECT written_at IS NULL FROM redaction_register_outbox")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(pending);
}

#[sqlx::test(migrations = "../migrations")]
async fn the_periodic_comparison_separates_mismatches_from_outages(pool: PgPool) {
    let directory = tempfile::tempdir().unwrap();
    let register = register_in(directory.path());
    adopt_identity(&pool, &register).await;
    compare_redaction_register(&pool, &register).await.unwrap();

    let other = tempfile::tempdir().unwrap();
    let foreign = register_in(other.path());
    foreign.put_identity(Uuid::now_v7()).await.unwrap();
    let mismatch = compare_redaction_register(&pool, &foreign)
        .await
        .unwrap_err();
    assert!(mismatch.is_mismatch());

    let empty = tempfile::tempdir().unwrap();
    let empty_register = register_in(empty.path());
    assert!(
        compare_redaction_register(&pool, &empty_register)
            .await
            .unwrap_err()
            .is_mismatch()
    );

    let owner = insert_identity(&pool).await;
    let live_media = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO media (id, owner_id, status, byte_size) VALUES ($1, $2, 'uploading', 1)",
    )
    .bind(live_media)
    .bind(owner)
    .execute(&pool)
    .await
    .unwrap();
    register
        .put_entry(media_removal(live_media), Bytes::from_static(b"{}"))
        .await
        .unwrap();
    let error = compare_redaction_register(&pool, &register)
        .await
        .unwrap_err();
    assert!(error.is_mismatch());
    assert!(error.to_string().contains(&live_media.to_string()));

    fs::remove_dir_all(directory.path()).unwrap();
    let outage = compare_redaction_register(&pool, &register)
        .await
        .unwrap_err();
    assert!(!outage.is_mismatch());
}

async fn insert_media_redaction(pool: &PgPool, owner: Uuid, media: Uuid, replay_of: Option<Uuid>) {
    sqlx::query(
        "INSERT INTO redactions
             (id, actor_id, category, case_reference, subject_type, subject_id, targets, affected,
              replay_of)
         VALUES ($1, $2, 'privacy', 'CASE-1', 'article', $3, '{}'::jsonb, $4, $5)",
    )
    .bind(Uuid::now_v7())
    .bind(owner)
    .bind(Uuid::now_v7())
    .bind(json!({ "media": [media] }))
    .bind(replay_of)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn the_case_check_counts_media_removed_from_the_register_as_written(pool: PgPool) {
    let owner = insert_identity(&pool).await;
    let replayed = insert_removed_media(&pool, owner).await;
    let never_registered = insert_removed_media(&pool, owner).await;
    insert_media_redaction(&pool, owner, replayed, Some(Uuid::now_v7())).await;
    insert_media_redaction(&pool, owner, never_registered, None).await;

    let report = check_redaction_case(&pool, &DocumentReads::default(), "CASE-1")
        .await
        .unwrap()
        .to_string();

    assert!(
        report.contains(&format!("register media_removal {replayed} written")),
        "{report}"
    );
    assert!(
        report.contains(&format!(
            "register media_removal {never_registered} pending"
        )),
        "{report}"
    );
}

async fn queue_removal(pool: &PgPool, media: Uuid, body: &Value) {
    sqlx::query(
        "INSERT INTO redaction_register_outbox (entry_id, kind, body)
         VALUES ($1, 'media_removal', $2)",
    )
    .bind(media)
    .bind(body.to_string().into_bytes())
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn accepts_an_earlier_removal_of_the_same_media(pool: PgPool) {
    let directory = tempfile::tempdir().unwrap();
    let register = register_in(directory.path());
    let removal = |media: Uuid, reason: &str| {
        json!({
            "kind": "media_removal",
            "version": 1,
            "id": media,
            "removed_at": "2026-12-21T10:00:00.000000Z",
            "reason": reason
        })
    };
    let known = Uuid::now_v7();
    let first = removal(known, "privacy").to_string();
    register
        .put_entry(media_removal(known), Bytes::from(first.clone()))
        .await
        .unwrap();
    queue_removal(&pool, known, &removal(known, "copyright")).await;
    let unreadable = Uuid::now_v7();
    register
        .put_entry(media_removal(unreadable), Bytes::from_static(b"{}"))
        .await
        .unwrap();
    queue_removal(&pool, unreadable, &removal(unreadable, "privacy")).await;

    let written = deliver_due_entries(&pool, &register).await.unwrap();

    assert_eq!(written, 1);
    let delivered: Vec<Uuid> = sqlx::query_scalar(
        "SELECT entry_id FROM redaction_register_outbox WHERE written_at IS NOT NULL",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(delivered, [known]);
    assert_eq!(
        fs::read_to_string(media_removal_file(directory.path(), known)).unwrap(),
        first
    );
}

async fn insert_verified_user(pool: &PgPool) -> Uuid {
    let id = insert_identity(pool).await;
    sqlx::query("INSERT INTO users (id) VALUES ($1)")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    id
}

#[sqlx::test(migrations = "../migrations")]
async fn an_interrupted_initialization_loses_no_removal_and_can_be_repeated(pool: PgPool) {
    let directory = tempfile::tempdir().unwrap();
    let register = register_in(directory.path());
    let owner = insert_identity(&pool).await;
    let media = insert_removed_media(&pool, owner).await;
    let left_behind = Uuid::now_v7();
    register.put_identity(left_behind).await.unwrap();

    let report = init_redaction_register(&pool, Some(&register), None, true)
        .await
        .unwrap();

    assert_eq!(report.register_id, left_behind);
    assert!(report.identity_adopted);
    assert!(report.to_string().contains("no other installation"));
    assert_eq!(report.media_removals_written, 1);
    assert!(
        register
            .read_entry(media_removal(media))
            .await
            .unwrap()
            .is_some()
    );
    check_redaction_register(&pool, Some(&register))
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn a_register_holding_entries_is_never_adopted_by_initialization(pool: PgPool) {
    let directory = tempfile::tempdir().unwrap();
    let register = register_in(directory.path());
    register.put_identity(Uuid::now_v7()).await.unwrap();
    register
        .put_entry(media_removal(Uuid::now_v7()), Bytes::from_static(b"{}"))
        .await
        .unwrap();

    assert!(matches!(
        init_redaction_register(&pool, Some(&register), None, true).await,
        Err(InitRegisterError::LocationNotEmpty)
    ));
}

#[sqlx::test(migrations = "../migrations")]
async fn reapplying_after_an_interrupted_initialization_registers_older_removals(pool: PgPool) {
    let directory = tempfile::tempdir().unwrap();
    let register = register_in(directory.path());
    let owner = insert_identity(&pool).await;
    let media = insert_removed_media(&pool, owner).await;
    register.put_identity(Uuid::now_v7()).await.unwrap();

    reapply_redactions(&pool, &register, &DocumentReads::default(), None)
        .await
        .unwrap();

    assert!(
        register
            .read_entry(media_removal(media))
            .await
            .unwrap()
            .is_some()
    );
    assert_eq!(
        register_unregistered_removals(&pool, &register)
            .await
            .unwrap(),
        0
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn registering_removals_repairs_installations_and_skips_known_objects(pool: PgPool) {
    let directory = tempfile::tempdir().unwrap();
    let register = register_in(directory.path());
    adopt_identity(&pool, &register).await;
    let owner = insert_identity(&pool).await;
    let unregistered = insert_removed_media(&pool, owner).await;
    let replayed = insert_removed_media(&pool, owner).await;
    register
        .put_entry(media_removal(replayed), Bytes::from_static(b"{}"))
        .await
        .unwrap();

    let queued = register_unregistered_removals(&pool, &register)
        .await
        .unwrap();

    assert_eq!(queued, 1);
    assert!(
        register
            .read_entry(media_removal(unregistered))
            .await
            .unwrap()
            .is_some()
    );
    let outbox: i64 = sqlx::query_scalar("SELECT count(*) FROM redaction_register_outbox")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(outbox, 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn the_periodic_comparison_still_finds_unknown_entries_next_to_a_stray_object(pool: PgPool) {
    let directory = tempfile::tempdir().unwrap();
    let register = register_in(directory.path());
    adopt_identity(&pool, &register).await;
    let owner = insert_identity(&pool).await;
    let live_media = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO media (id, owner_id, status, byte_size) VALUES ($1, $2, 'uploading', 1)",
    )
    .bind(live_media)
    .bind(owner)
    .execute(&pool)
    .await
    .unwrap();
    fs::write(
        directory
            .path()
            .join("redaction-register")
            .join("stray.txt"),
        b"x",
    )
    .unwrap();

    let stray = compare_redaction_register(&pool, &register)
        .await
        .unwrap_err();
    assert!(matches!(stray, RegisterCheckError::UnrecognisedObject(_)));
    assert!(!stray.is_mismatch());

    register
        .put_entry(media_removal(live_media), Bytes::from_static(b"{}"))
        .await
        .unwrap();
    let unknown = compare_redaction_register(&pool, &register)
        .await
        .unwrap_err();
    assert!(unknown.is_mismatch());
}

#[sqlx::test(migrations = "../migrations")]
async fn the_previous_register_guard_looks_at_media_and_other_accounts(pool: PgPool) {
    let directory = tempfile::tempdir().unwrap();
    let register = register_in(directory.path());
    let administrator = insert_verified_user(&pool).await;
    sqlx::query("DELETE FROM identities WHERE id <> $1")
        .bind(administrator)
        .execute(&pool)
        .await
        .unwrap();

    insert_verified_user(&pool).await;
    assert!(matches!(
        init_redaction_register(&pool, Some(&register), None, false).await,
        Err(InitRegisterError::PreviousRegisterPossible)
    ));
    sqlx::query("DELETE FROM users WHERE id <> $1")
        .bind(administrator)
        .execute(&pool)
        .await
        .unwrap();

    insert_removed_media(&pool, administrator).await;
    assert!(matches!(
        init_redaction_register(&pool, Some(&register), None, false).await,
        Err(InitRegisterError::PreviousRegisterPossible)
    ));
    sqlx::query("DELETE FROM media")
        .execute(&pool)
        .await
        .unwrap();

    init_redaction_register(&pool, Some(&register), None, false)
        .await
        .unwrap();
}
