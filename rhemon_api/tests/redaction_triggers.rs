// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::unwrap_used)]

#[path = "common/migrations.rs"]
mod migrations;

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, PgConnection, PgPool};
use uuid::Uuid;

use migrations::{apply_all_migrations, apply_migrations_before};

const HARDENED_REPLAY_MIGRATION: i64 = 20_261_221_150_000;
const CLEARED_PRESENTATION_MIGRATION: i64 = 20_261_227_090_000;
const RESTRICT_VIOLATION: &str = "23001";
const CHECK_VIOLATION: &str = "23514";
const REMAP_PAIRS: usize = 10_000;
const REMAP_DOCUMENT_BYTES: usize = 8 * 1024 * 1024;
const REMAP_TIME_BOUND: Duration = Duration::from_secs(30);

struct Fixture {
    article: Uuid,
    root: Uuid,
    head: Uuid,
    author: Uuid,
    address: Uuid,
    old_id: Uuid,
}

fn error_code(error: &sqlx::Error) -> String {
    error
        .as_database_error()
        .and_then(|error| error.code())
        .map(|code| code.into_owned())
        .unwrap_or_default()
}

fn head_document(old_id: Uuid) -> Value {
    json!({ "nodes": { old_id.to_string(): { "type": "text", "text": "kept" } } })
}

async fn fixture(pool: &PgPool, slug: &str) -> Fixture {
    let author = Uuid::now_v7();
    sqlx::query("INSERT INTO identities (id, kind, username) VALUES ($1, 'bot', $2)")
        .bind(author)
        .bind(format!("author-{slug}"))
        .execute(pool)
        .await
        .unwrap();
    let article = Uuid::now_v7();
    let root = Uuid::now_v7();
    let head = Uuid::now_v7();
    let old_id = Uuid::now_v7();
    let mut transaction = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO articles (id, slug, language, title, head_revision_id)
         VALUES ($1, $2, 'en', 'Title', $3)",
    )
    .bind(article)
    .bind(slug)
    .bind(head)
    .execute(&mut *transaction)
    .await
    .unwrap();
    let address: Uuid = sqlx::query_scalar(
        "INSERT INTO article_addresses (language, slug, article_id) VALUES ('en', $1, $2)
         RETURNING id",
    )
    .bind(slug)
    .bind(article)
    .fetch_one(&mut *transaction)
    .await
    .unwrap();
    for (id, parent) in [(root, None), (head, Some(root))] {
        sqlx::query(
            "INSERT INTO article_revisions
                 (id, article_id, parent_revision_id, author_identity_id, summary,
                  schema_version, document)
             VALUES ($1, $2, $3, $4, 'Summary', 1, $5)",
        )
        .bind(id)
        .bind(article)
        .bind(parent)
        .bind(author)
        .bind(head_document(old_id))
        .execute(&mut *transaction)
        .await
        .unwrap();
    }
    transaction.commit().await.unwrap();
    Fixture {
        article,
        root,
        head,
        author,
        address,
        old_id,
    }
}

async fn insert_redaction(connection: &mut PgConnection, article: Uuid, affected: &Value) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO redactions
             (id, actor_id, category, case_reference, subject_type, subject_id, targets, affected)
         VALUES ($1, $2, 'privacy', 'T-1', 'article', $3,
                 jsonb_build_object(
                     'summaries',
                     (SELECT jsonb_agg(id) FROM article_revisions WHERE article_id = $3)),
                 $4)",
    )
    .bind(id)
    .bind(Uuid::now_v7())
    .bind(article)
    .bind(affected)
    .execute(&mut *connection)
    .await
    .unwrap();
    id
}

async fn bind(connection: &mut PgConnection, redaction: Uuid) {
    sqlx::query("SELECT set_config('rhemon.redaction_id', $1, true)")
        .bind(redaction.to_string())
        .execute(connection)
        .await
        .unwrap();
}

async fn treat(
    connection: &mut PgConnection,
    redaction: Uuid,
    revision: Uuid,
    treatment: &str,
    head_mapping: Option<&Value>,
) {
    sqlx::query(
        "INSERT INTO redaction_revisions (redaction_id, revision_id, treatment, head_mapping)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(redaction)
    .bind(revision)
    .bind(treatment)
    .bind(head_mapping)
    .execute(connection)
    .await
    .unwrap();
}

async fn bound_transaction(
    pool: &PgPool,
    article: Uuid,
    affected: &Value,
) -> (sqlx::Transaction<'static, sqlx::Postgres>, Uuid) {
    let mut transaction = pool.begin().await.unwrap();
    let redaction = insert_redaction(&mut transaction, article, affected).await;
    bind(&mut transaction, redaction).await;
    (transaction, redaction)
}

async fn update_error(connection: &mut PgConnection, statement: &str) -> String {
    let error = sqlx::query(AssertSqlSafe(statement.to_owned()))
        .execute(connection)
        .await
        .unwrap_err();
    error_code(&error)
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_updates_without_a_redaction(pool: PgPool) {
    let fixture = fixture(&pool, "plain").await;
    let statement = format!(
        "UPDATE article_revisions SET summary = '', summary_redacted = true WHERE id = '{}'",
        fixture.root
    );
    assert_eq!(
        update_error(&mut pool.acquire().await.unwrap(), &statement).await,
        RESTRICT_VIOLATION
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_a_redaction_of_an_earlier_transaction(pool: PgPool) {
    let fixture = fixture(&pool, "stale").await;
    let mut earlier = pool.begin().await.unwrap();
    let redaction = insert_redaction(&mut earlier, fixture.article, &json!({})).await;
    treat(&mut earlier, redaction, fixture.root, "redacted", None).await;
    earlier.commit().await.unwrap();

    let mut transaction = pool.begin().await.unwrap();
    bind(&mut transaction, redaction).await;
    let statement = format!(
        "UPDATE article_revisions SET summary = '', summary_redacted = true,
             redacted_at = now() WHERE id = '{}'",
        fixture.root
    );
    assert_eq!(
        update_error(&mut transaction, &statement).await,
        RESTRICT_VIOLATION
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_a_redaction_inserted_in_a_savepoint(pool: PgPool) {
    let fixture = fixture(&pool, "savepoint").await;
    let mut transaction = pool.begin().await.unwrap();
    sqlx::query("SAVEPOINT inner_redaction")
        .execute(&mut *transaction)
        .await
        .unwrap();
    let redaction = insert_redaction(&mut transaction, fixture.article, &json!({})).await;
    treat(&mut transaction, redaction, fixture.root, "redacted", None).await;
    bind(&mut transaction, redaction).await;
    let statement = format!(
        "UPDATE article_revisions SET summary = '', summary_redacted = true,
             redacted_at = now() WHERE id = '{}'",
        fixture.root
    );
    assert_eq!(
        update_error(&mut transaction, &statement).await,
        RESTRICT_VIOLATION
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn accepts_a_bound_redaction_of_a_listed_revision(pool: PgPool) {
    let fixture = fixture(&pool, "bound").await;
    let (mut transaction, redaction) = bound_transaction(&pool, fixture.article, &json!({})).await;
    treat(&mut transaction, redaction, fixture.root, "redacted", None).await;
    let result = sqlx::query(
        "UPDATE article_revisions
         SET summary = '', summary_redacted = true,
             redacted_at = (SELECT created_at FROM redactions WHERE id = $2),
             document = '{\"redacted\": true}'::jsonb
         WHERE id = $1",
    )
    .bind(fixture.root)
    .bind(redaction)
    .execute(&mut *transaction)
    .await
    .unwrap();
    assert_eq!(result.rows_affected(), 1);
    transaction.commit().await.unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_revisions_of_another_article_and_unlisted_revisions(pool: PgPool) {
    let first = fixture(&pool, "first").await;
    let second = fixture(&pool, "second").await;
    let (mut transaction, redaction) = bound_transaction(&pool, first.article, &json!({})).await;
    treat(&mut transaction, redaction, first.root, "redacted", None).await;
    for revision in [second.root, first.head] {
        let statement = format!(
            "UPDATE article_revisions SET summary = '', summary_redacted = true,
                 redacted_at = now() WHERE id = '{revision}'"
        );
        sqlx::query("SAVEPOINT attempt")
            .execute(&mut *transaction)
            .await
            .unwrap();
        assert_eq!(
            update_error(&mut transaction, &statement).await,
            RESTRICT_VIOLATION
        );
        sqlx::query("ROLLBACK TO SAVEPOINT attempt")
            .execute(&mut *transaction)
            .await
            .unwrap();
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_changes_to_protected_columns_and_deletions(pool: PgPool) {
    let fixture = fixture(&pool, "protected").await;
    let (mut transaction, redaction) = bound_transaction(&pool, fixture.article, &json!({})).await;
    treat(&mut transaction, redaction, fixture.root, "redacted", None).await;
    let statements = [
        format!(
            "UPDATE article_revisions SET created_at = now() - interval '1 day',
                 redacted_at = now() WHERE id = '{}'",
            fixture.root
        ),
        format!(
            "UPDATE article_revisions SET schema_version = 2, redacted_at = now()
             WHERE id = '{}'",
            fixture.root
        ),
        format!(
            "UPDATE article_revisions SET author_identity_id = '{}', redacted_at = now()
             WHERE id = '{}'",
            Uuid::now_v7(),
            fixture.root
        ),
        format!(
            "UPDATE article_revisions SET licence_key = 'Other', licence_terms_version = '9',
                 redacted_at = now() WHERE id = '{}'",
            fixture.root
        ),
        format!(
            "DELETE FROM article_revisions WHERE id = '{}'",
            fixture.root
        ),
        "TRUNCATE article_revisions CASCADE".to_owned(),
        format!(
            "UPDATE article_revisions SET summary = 'Other', redacted_at = now()
             WHERE id = '{}'",
            fixture.root
        ),
    ];
    for statement in statements {
        sqlx::query("SAVEPOINT attempt")
            .execute(&mut *transaction)
            .await
            .unwrap();
        let code = update_error(&mut transaction, &statement).await;
        assert!(
            code == RESTRICT_VIOLATION || code == "23503",
            "{statement}: {code}"
        );
        sqlx::query("ROLLBACK TO SAVEPOINT attempt")
            .execute(&mut *transaction)
            .await
            .unwrap();
    }
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT summary FROM article_revisions WHERE id = $1")
            .bind(fixture.root)
            .fetch_one(&mut *transaction)
            .await
            .unwrap(),
        "Summary"
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_redacted_summaries_and_times_from_going_back(pool: PgPool) {
    let fixture = fixture(&pool, "forward").await;
    let (mut transaction, redaction) = bound_transaction(&pool, fixture.article, &json!({})).await;
    treat(&mut transaction, redaction, fixture.root, "redacted", None).await;
    sqlx::query(
        "UPDATE article_revisions
         SET summary = '', summary_redacted = true,
             redacted_at = (SELECT created_at FROM redactions WHERE id = $2)
         WHERE id = $1",
    )
    .bind(fixture.root)
    .bind(redaction)
    .execute(&mut *transaction)
    .await
    .unwrap();
    transaction.commit().await.unwrap();

    let (mut transaction, redaction) = bound_transaction(&pool, fixture.article, &json!({})).await;
    treat(&mut transaction, redaction, fixture.root, "redacted", None).await;
    for set in [
        "summary_redacted = false, redacted_at = now()",
        "redacted_at = NULL",
        "summary = 'Back', redacted_at = now()",
    ] {
        sqlx::query("SAVEPOINT attempt")
            .execute(&mut *transaction)
            .await
            .unwrap();
        let statement = format!(
            "UPDATE article_revisions SET {set} WHERE id = '{}'",
            fixture.root
        );
        let code = update_error(&mut transaction, &statement).await;
        assert!(
            code == RESTRICT_VIOLATION || code == CHECK_VIOLATION,
            "{set}: {code}"
        );
        sqlx::query("ROLLBACK TO SAVEPOINT attempt")
            .execute(&mut *transaction)
            .await
            .unwrap();
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn verifies_remaps_with_a_bijection(pool: PgPool) {
    let fixture = fixture(&pool, "remap").await;
    let fresh = Uuid::now_v7();
    let mapping = json!({ fixture.old_id.to_string(): fresh.to_string() });
    let (mut transaction, redaction) = bound_transaction(&pool, fixture.article, &json!({})).await;
    treat(
        &mut transaction,
        redaction,
        fixture.head,
        "remapped",
        Some(&mapping),
    )
    .await;

    let exact = head_document(fresh);
    let wrong_text =
        json!({ "nodes": { fresh.to_string(): { "type": "text", "text": "changed" } } });
    let unknown_id = head_document(Uuid::now_v7());
    for (document, accepted) in [(&wrong_text, false), (&unknown_id, false), (&exact, true)] {
        sqlx::query("SAVEPOINT attempt")
            .execute(&mut *transaction)
            .await
            .unwrap();
        let result = sqlx::query("UPDATE article_revisions SET document = $2 WHERE id = $1")
            .bind(fixture.head)
            .bind(document)
            .execute(&mut *transaction)
            .await;
        assert_eq!(result.is_ok(), accepted);
        if accepted {
            break;
        }
        sqlx::query("ROLLBACK TO SAVEPOINT attempt")
            .execute(&mut *transaction)
            .await
            .unwrap();
    }
    transaction.commit().await.unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_remaps_that_reuse_new_ids_or_change_other_columns(pool: PgPool) {
    let fixture = fixture(&pool, "remap-guards").await;
    let fresh = Uuid::now_v7();
    let mapping = json!({ fixture.old_id.to_string(): fresh.to_string() });
    let (mut transaction, redaction) = bound_transaction(&pool, fixture.article, &json!({})).await;
    treat(
        &mut transaction,
        redaction,
        fixture.head,
        "remapped",
        Some(&mapping),
    )
    .await;
    treat(
        &mut transaction,
        redaction,
        fixture.root,
        "remapped",
        Some(&mapping),
    )
    .await;

    let statements = [
        format!(
            "UPDATE article_revisions SET summary = '', summary_redacted = true
             WHERE id = '{}'",
            fixture.head
        ),
        format!(
            "UPDATE article_revisions SET redacted_at = now() WHERE id = '{}'",
            fixture.head
        ),
        format!(
            "UPDATE article_revisions
             SET document = jsonb_build_object('nodes', jsonb_build_object('{old}',
                 jsonb_build_object('type', 'text', 'text', '{fresh}')))
             WHERE id = '{}'",
            fixture.head,
            old = fixture.old_id,
            fresh = fresh
        ),
        format!(
            "UPDATE article_revisions SET document = '{}'::jsonb WHERE id = '{}'",
            head_document(fresh),
            fixture.root
        ),
    ];
    for statement in statements {
        sqlx::query("SAVEPOINT attempt")
            .execute(&mut *transaction)
            .await
            .unwrap();
        assert_eq!(
            update_error(&mut transaction, &statement).await,
            RESTRICT_VIOLATION,
            "{statement}"
        );
        sqlx::query("ROLLBACK TO SAVEPOINT attempt")
            .execute(&mut *transaction)
            .await
            .unwrap();
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn ignores_planted_strings_when_checking_a_remap(pool: PgPool) {
    let fixture = fixture(&pool, "planted").await;
    let fresh = Uuid::now_v7();
    let planted = format!("quoted \"{}\" and {}", fixture.old_id, fixture.old_id);
    let stored = json!({
        "nodes": { fixture.old_id.to_string(): { "text": planted, "media": fixture.old_id } }
    });
    sqlx::query("ALTER TABLE article_revisions DISABLE TRIGGER article_revisions_immutable")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE article_revisions SET document = $2 WHERE id = $1")
        .bind(fixture.head)
        .bind(&stored)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("ALTER TABLE article_revisions ENABLE TRIGGER article_revisions_immutable")
        .execute(&pool)
        .await
        .unwrap();
    let mapping = json!({ fixture.old_id.to_string(): fresh.to_string() });
    let (mut transaction, redaction) = bound_transaction(&pool, fixture.article, &json!({})).await;
    treat(
        &mut transaction,
        redaction,
        fixture.head,
        "remapped",
        Some(&mapping),
    )
    .await;
    let remapped = json!({
        "nodes": { fresh.to_string(): { "text": planted, "media": fixture.old_id } }
    });
    sqlx::query("UPDATE article_revisions SET document = $2 WHERE id = $1")
        .bind(fixture.head)
        .bind(&remapped)
        .execute(&mut *transaction)
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn rejects_remaps_of_revisions_that_are_not_the_head(pool: PgPool) {
    let fixture = fixture(&pool, "not-head").await;
    let fresh = Uuid::now_v7();
    let mapping = json!({ fixture.old_id.to_string(): fresh.to_string() });
    let (mut transaction, redaction) = bound_transaction(&pool, fixture.article, &json!({})).await;
    treat(
        &mut transaction,
        redaction,
        fixture.root,
        "remapped",
        Some(&mapping),
    )
    .await;
    let statement = format!(
        "UPDATE article_revisions SET document = '{}'::jsonb WHERE id = '{}'",
        head_document(fresh),
        fixture.root
    );
    assert_eq!(
        update_error(&mut transaction, &statement).await,
        RESTRICT_VIOLATION
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn remaps_ten_thousand_pairs_in_a_large_document_within_a_bound(pool: PgPool) {
    let fixture = fixture(&pool, "large").await;
    let pairs: Vec<(Uuid, Uuid)> = (0..REMAP_PAIRS)
        .map(|_| (Uuid::now_v7(), Uuid::now_v7()))
        .collect();
    let padding = "x".repeat(REMAP_DOCUMENT_BYTES / REMAP_PAIRS - 120);
    let build = |pick: fn(&(Uuid, Uuid)) -> Uuid| {
        let nodes: serde_json::Map<String, Value> = pairs
            .iter()
            .map(|pair| {
                (
                    pick(pair).to_string(),
                    json!({ "type": "text", "text": padding, "ref": pick(pair) }),
                )
            })
            .collect();
        json!({ "nodes": nodes })
    };
    let old_document = build(|pair| pair.0);
    let new_document = build(|pair| pair.1);
    let mapping: serde_json::Map<String, Value> = pairs
        .iter()
        .map(|(old, fresh)| (old.to_string(), json!(fresh.to_string())))
        .collect();
    sqlx::query("ALTER TABLE article_revisions DISABLE TRIGGER article_revisions_immutable")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE article_revisions SET document = $2 WHERE id = $1")
        .bind(fixture.head)
        .bind(&old_document)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("ALTER TABLE article_revisions ENABLE TRIGGER article_revisions_immutable")
        .execute(&pool)
        .await
        .unwrap();

    let (mut transaction, redaction) = bound_transaction(&pool, fixture.article, &json!({})).await;
    treat(
        &mut transaction,
        redaction,
        fixture.head,
        "remapped",
        Some(&Value::Object(mapping)),
    )
    .await;
    let started = Instant::now();
    sqlx::query("UPDATE article_revisions SET document = $2 WHERE id = $1")
        .bind(fixture.head)
        .bind(&new_document)
        .execute(&mut *transaction)
        .await
        .unwrap();
    assert!(
        started.elapsed() < REMAP_TIME_BOUND,
        "{:?}",
        started.elapsed()
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_redaction_records_immutable(pool: PgPool) {
    let fixture = fixture(&pool, "records").await;
    let mut transaction = pool.begin().await.unwrap();
    let redaction = insert_redaction(&mut transaction, fixture.article, &json!({})).await;
    treat(&mut transaction, redaction, fixture.root, "unchanged", None).await;
    let element = Uuid::now_v7();
    for table in ["redacted_elements", "redaction_markers"] {
        sqlx::query(AssertSqlSafe(format!(
            "INSERT INTO {table} (subject_id, element_id, redaction_id) VALUES ($1, $2, $3)"
        )))
        .bind(fixture.article)
        .bind(element)
        .bind(redaction)
        .execute(&mut *transaction)
        .await
        .unwrap();
    }
    sqlx::query(
        "INSERT INTO redaction_cleared_fields (subject_id, element_id, field, redaction_id)
         VALUES ($1, $2, 'name', $3)",
    )
    .bind(fixture.article)
    .bind(element)
    .bind(redaction)
    .execute(&mut *transaction)
    .await
    .unwrap();
    sqlx::query("INSERT INTO redaction_register_identity (register_id) VALUES (gen_random_uuid())")
        .execute(&mut *transaction)
        .await
        .unwrap();
    transaction.commit().await.unwrap();

    for table in [
        "redactions",
        "redaction_revisions",
        "redacted_elements",
        "redaction_markers",
        "redaction_cleared_fields",
        "redaction_register_identity",
    ] {
        for statement in [
            format!("DELETE FROM {table}"),
            format!("TRUNCATE {table} CASCADE"),
        ] {
            let error = sqlx::query(AssertSqlSafe(statement.clone()))
                .execute(&pool)
                .await
                .unwrap_err();
            assert_eq!(error_code(&error), RESTRICT_VIOLATION, "{statement}");
        }
    }
    for statement in [
        "UPDATE redactions SET category = 'other'",
        "UPDATE redaction_revisions SET treatment = 'redacted'",
        "UPDATE redacted_elements SET element_id = gen_random_uuid()",
        "UPDATE redaction_markers SET element_id = gen_random_uuid()",
        "UPDATE redaction_cleared_fields SET field = 'description'",
        "UPDATE redaction_register_identity SET register_id = gen_random_uuid()",
    ] {
        let error = sqlx::query(statement).execute(&pool).await.unwrap_err();
        assert_eq!(error_code(&error), RESTRICT_VIOLATION, "{statement}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn lets_two_redactions_retire_the_same_element(pool: PgPool) {
    let fixture = fixture(&pool, "split").await;
    let element = Uuid::now_v7();
    for _ in 0..2 {
        let mut transaction = pool.begin().await.unwrap();
        let redaction = insert_redaction(&mut transaction, fixture.article, &json!({})).await;
        sqlx::query(
            "INSERT INTO redacted_elements (subject_id, element_id, redaction_id)
             VALUES ($1, $2, $3)",
        )
        .bind(fixture.article)
        .bind(element)
        .bind(redaction)
        .execute(&mut *transaction)
        .await
        .unwrap();
        transaction.commit().await.unwrap();
    }
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM redacted_elements")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 2);
}

#[sqlx::test(migrations = "../migrations")]
async fn lets_uploading_media_be_marked_removed(pool: PgPool) {
    let fixture = fixture(&pool, "media").await;
    let media = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO media (id, owner_id, status, byte_size) VALUES ($1, $2, 'uploading', 100)",
    )
    .bind(media)
    .bind(fixture.author)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE media SET status = 'removed', removed_at = now(), removal_reason = 'other'
         WHERE id = $1",
    )
    .bind(media)
    .execute(&pool)
    .await
    .unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn marks_an_address_redacted_only_once_and_only_when_bound(pool: PgPool) {
    let fixture = fixture(&pool, "address").await;
    let statement = format!(
        "UPDATE article_addresses SET redacted_at = now() WHERE id = '{}'",
        fixture.address
    );
    assert_eq!(
        update_error(&mut pool.acquire().await.unwrap(), &statement).await,
        RESTRICT_VIOLATION
    );

    let unlisted = json!({ "addresses": [Uuid::now_v7()] });
    let (mut transaction, _) = bound_transaction(&pool, fixture.article, &unlisted).await;
    assert_eq!(
        update_error(&mut transaction, &statement).await,
        RESTRICT_VIOLATION
    );
    drop(transaction);

    let listed = json!({ "addresses": [fixture.address] });
    let (mut transaction, redaction) = bound_transaction(&pool, fixture.article, &listed).await;
    sqlx::query(
        "UPDATE article_addresses
         SET redacted_at = (SELECT created_at FROM redactions WHERE id = $2)
         WHERE id = $1",
    )
    .bind(fixture.address)
    .bind(redaction)
    .execute(&mut *transaction)
    .await
    .unwrap();
    for statement in [
        format!(
            "UPDATE article_addresses SET redacted_at = NULL WHERE id = '{}'",
            fixture.address
        ),
        format!(
            "UPDATE article_addresses SET redacted_at = now() WHERE id = '{}'",
            fixture.address
        ),
        format!(
            "DELETE FROM article_addresses WHERE id = '{}'",
            fixture.address
        ),
    ] {
        sqlx::query("SAVEPOINT attempt")
            .execute(&mut *transaction)
            .await
            .unwrap();
        assert_eq!(
            update_error(&mut transaction, &statement).await,
            RESTRICT_VIOLATION
        );
        sqlx::query("ROLLBACK TO SAVEPOINT attempt")
            .execute(&mut *transaction)
            .await
            .unwrap();
    }
    transaction.commit().await.unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn clears_an_address_change_reason_only_once_and_only_when_bound(pool: PgPool) {
    let fixture = fixture(&pool, "reason").await;
    let change = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO article_addresses (language, slug, article_id) VALUES ('en', 'reason-new', $1)",
    )
    .bind(fixture.article)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO article_address_changes
             (id, article_id, previous_language, previous_slug, language, slug, claims_address,
              reason, actor_id)
         VALUES ($1, $2, 'en', 'reason', 'en', 'reason-new', true, 'Because', $3)",
    )
    .bind(change)
    .bind(fixture.article)
    .bind(fixture.author)
    .execute(&pool)
    .await
    .unwrap();
    let statement = format!(
        "UPDATE article_address_changes SET reason = NULL, reason_redacted = true WHERE id = '{change}'"
    );
    assert_eq!(
        update_error(&mut pool.acquire().await.unwrap(), &statement).await,
        RESTRICT_VIOLATION
    );

    let listed = json!({ "address_change_reasons": [change] });
    let (mut transaction, _) = bound_transaction(&pool, fixture.article, &listed).await;
    sqlx::query("UPDATE article_address_changes SET reason = 'Edited' WHERE id = $1")
        .bind(change)
        .execute(&mut *transaction)
        .await
        .unwrap_err();
    drop(transaction);

    let (mut transaction, _) = bound_transaction(&pool, fixture.article, &listed).await;
    sqlx::query(AssertSqlSafe(statement.clone()))
        .execute(&mut *transaction)
        .await
        .unwrap();
    for statement in [
        format!(
            "UPDATE article_address_changes SET reason = 'Back', reason_redacted = false WHERE id = '{change}'"
        ),
        format!("UPDATE article_address_changes SET reason_redacted = false WHERE id = '{change}'"),
        format!("DELETE FROM article_address_changes WHERE id = '{change}'"),
    ] {
        sqlx::query("SAVEPOINT attempt")
            .execute(&mut *transaction)
            .await
            .unwrap();
        let code = update_error(&mut transaction, &statement).await;
        assert!(
            code == RESTRICT_VIOLATION || code == CHECK_VIOLATION,
            "{statement}: {code}"
        );
        sqlx::query("ROLLBACK TO SAVEPOINT attempt")
            .execute(&mut *transaction)
            .await
            .unwrap();
    }
    transaction.commit().await.unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_redacted_titles_to_be_empty(pool: PgPool) {
    let fixture = fixture(&pool, "title").await;
    sqlx::query("UPDATE articles SET title = '', title_redacted = true WHERE id = $1")
        .bind(fixture.article)
        .execute(&pool)
        .await
        .unwrap();
    for statement in [
        "UPDATE articles SET title_redacted = false",
        "UPDATE articles SET title = 'Back'",
    ] {
        let error = sqlx::query(statement).execute(&pool).await.unwrap_err();
        assert_eq!(error_code(&error), CHECK_VIOLATION, "{statement}");
    }
    sqlx::query("UPDATE articles SET title = 'Back', title_redacted = false")
        .execute(&pool)
        .await
        .unwrap();
    let error = sqlx::query("UPDATE articles SET title = ''")
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(error_code(&error), CHECK_VIOLATION);
}

#[sqlx::test(migrations = "../migrations")]
async fn protects_columns_added_after_the_trigger(pool: PgPool) {
    let fixture = fixture(&pool, "later").await;
    sqlx::query("ALTER TABLE article_revisions ADD COLUMN later_note TEXT")
        .execute(&pool)
        .await
        .unwrap();
    let (mut transaction, redaction) = bound_transaction(&pool, fixture.article, &json!({})).await;
    treat(&mut transaction, redaction, fixture.root, "redacted", None).await;
    let statement = format!(
        "UPDATE article_revisions SET later_note = 'x',
             redacted_at = (SELECT created_at FROM redactions WHERE id = '{redaction}')
         WHERE id = '{}'",
        fixture.root
    );
    assert_eq!(
        update_error(&mut transaction, &statement).await,
        RESTRICT_VIOLATION
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn lets_an_unchanged_revision_lose_only_its_summary(pool: PgPool) {
    let fixture = fixture(&pool, "unchanged").await;
    let (mut transaction, redaction) = bound_transaction(&pool, fixture.article, &json!({})).await;
    treat(&mut transaction, redaction, fixture.root, "unchanged", None).await;
    let changed_document = format!(
        "UPDATE article_revisions SET summary = '', summary_redacted = true,
             document = '{{\"other\": true}}'::jsonb,
             redacted_at = (SELECT created_at FROM redactions WHERE id = '{redaction}')
         WHERE id = '{}'",
        fixture.root
    );
    sqlx::query("SAVEPOINT attempt")
        .execute(&mut *transaction)
        .await
        .unwrap();
    assert_eq!(
        update_error(&mut transaction, &changed_document).await,
        RESTRICT_VIOLATION
    );
    sqlx::query("ROLLBACK TO SAVEPOINT attempt")
        .execute(&mut *transaction)
        .await
        .unwrap();
    let result = sqlx::query(
        "UPDATE article_revisions SET summary = '', summary_redacted = true,
             redacted_at = (SELECT created_at FROM redactions WHERE id = $2)
         WHERE id = $1",
    )
    .bind(fixture.root)
    .bind(redaction)
    .execute(&mut *transaction)
    .await
    .unwrap();
    assert_eq!(result.rows_affected(), 1);
}

async fn bound_transaction_with_targets(
    pool: &PgPool,
    article: Uuid,
    targets: &Value,
) -> (sqlx::Transaction<'static, sqlx::Postgres>, Uuid) {
    let mut transaction = pool.begin().await.unwrap();
    let redaction = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO redactions
             (id, actor_id, category, case_reference, subject_type, subject_id, targets, affected)
         VALUES ($1, $2, 'privacy', 'T-1', 'article', $3, $4, '{}'::jsonb)",
    )
    .bind(redaction)
    .bind(Uuid::now_v7())
    .bind(article)
    .bind(targets)
    .execute(&mut *transaction)
    .await
    .unwrap();
    bind(&mut transaction, redaction).await;
    (transaction, redaction)
}

fn clear_summary(revision: Uuid, redaction: Uuid) -> String {
    format!(
        "UPDATE article_revisions SET summary = '', summary_redacted = true,
             redacted_at = (SELECT created_at FROM redactions WHERE id = '{redaction}')
         WHERE id = '{revision}'"
    )
}

#[sqlx::test(migrations = "../migrations")]
async fn clears_only_the_summaries_the_redaction_targets(pool: PgPool) {
    let fixture = fixture(&pool, "summary-targets").await;
    let targets = json!({ "summaries": [fixture.head] });
    let (mut transaction, redaction) =
        bound_transaction_with_targets(&pool, fixture.article, &targets).await;
    treat(&mut transaction, redaction, fixture.root, "redacted", None).await;
    treat(&mut transaction, redaction, fixture.head, "redacted", None).await;

    let untargeted = clear_summary(fixture.root, redaction);
    assert_eq!(
        update_error(&mut transaction, &untargeted).await,
        RESTRICT_VIOLATION
    );
    drop(transaction);

    let targets = json!({ "summaries": [fixture.head] });
    let (mut transaction, redaction) =
        bound_transaction_with_targets(&pool, fixture.article, &targets).await;
    treat(&mut transaction, redaction, fixture.head, "redacted", None).await;
    let result = sqlx::query(sqlx::AssertSqlSafe(clear_summary(fixture.head, redaction)))
        .execute(&mut *transaction)
        .await
        .unwrap();
    assert_eq!(result.rows_affected(), 1);
    transaction.commit().await.unwrap();
}

#[sqlx::test(migrations = "../migrations")]
async fn clears_every_treated_summary_when_all_elements_are_targeted(pool: PgPool) {
    let fixture = fixture(&pool, "summary-all").await;
    let targets = json!({ "revisions": "all", "elements": "all" });
    let (mut transaction, redaction) =
        bound_transaction_with_targets(&pool, fixture.article, &targets).await;
    treat(&mut transaction, redaction, fixture.root, "redacted", None).await;
    let result = sqlx::query(sqlx::AssertSqlSafe(clear_summary(fixture.root, redaction)))
        .execute(&mut *transaction)
        .await
        .unwrap();
    assert_eq!(result.rows_affected(), 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn verifies_the_remap_of_a_head_whose_summary_is_redacted_too(pool: PgPool) {
    let fixture = fixture(&pool, "summary-remap").await;
    let fresh = Uuid::now_v7();
    let mapping = json!({ fixture.old_id.to_string(): fresh.to_string() });
    let targets = json!({ "summaries": [fixture.head] });
    let (mut transaction, redaction) =
        bound_transaction_with_targets(&pool, fixture.article, &targets).await;
    treat(
        &mut transaction,
        redaction,
        fixture.head,
        "redacted",
        Some(&mapping),
    )
    .await;
    let statement = |document: &Value| {
        format!(
            "UPDATE article_revisions SET summary = '', summary_redacted = true,
                 document = '{document}'::jsonb,
                 redacted_at = (SELECT created_at FROM redactions WHERE id = '{redaction}')
             WHERE id = '{}'",
            fixture.head
        )
    };

    sqlx::query("SAVEPOINT attempt")
        .execute(&mut *transaction)
        .await
        .unwrap();
    let unrelated = json!({ "nodes": { "other": { "type": "text", "text": "kept" } } });
    assert_eq!(
        update_error(&mut transaction, &statement(&unrelated)).await,
        RESTRICT_VIOLATION
    );
    sqlx::query("ROLLBACK TO SAVEPOINT attempt")
        .execute(&mut *transaction)
        .await
        .unwrap();

    let result = sqlx::query(sqlx::AssertSqlSafe(statement(&head_document(fresh))))
        .execute(&mut *transaction)
        .await
        .unwrap();
    assert_eq!(result.rows_affected(), 1);
}

async fn bound_replay(
    pool: &PgPool,
    article: Uuid,
    targets: &Value,
    affected: &Value,
) -> (sqlx::Transaction<'static, sqlx::Postgres>, Uuid) {
    let mut transaction = pool.begin().await.unwrap();
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO redactions
             (id, category, case_reference, subject_type, subject_id, targets, affected, replay_of)
         VALUES ($1, 'privacy', 'T-1', 'article', $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(article)
    .bind(targets)
    .bind(affected)
    .bind(Uuid::now_v7())
    .execute(&mut *transaction)
    .await
    .unwrap();
    bind(&mut transaction, id).await;
    (transaction, id)
}

#[sqlx::test(migrations = "../migrations")]
async fn keeps_every_summary_when_the_redaction_names_none(pool: PgPool) {
    let fixture = fixture(&pool, "summary-none").await;
    for targets in [
        json!({}),
        json!({ "elements": [fixture.old_id] }),
        json!({ "summaries": null }),
        json!({ "summaries": [] }),
    ] {
        let (mut transaction, redaction) =
            bound_transaction_with_targets(&pool, fixture.article, &targets).await;
        treat(&mut transaction, redaction, fixture.root, "redacted", None).await;
        assert_eq!(
            update_error(&mut transaction, &clear_summary(fixture.root, redaction)).await,
            RESTRICT_VIOLATION,
            "{targets}"
        );
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn accepts_recorded_summaries_only_from_a_replay(pool: PgPool) {
    let fixture = fixture(&pool, "summary-replay").await;
    let targets = json!({ "summaries": [fixture.head] });
    let affected = json!({ "summaries": [fixture.root] });

    let mut transaction = pool.begin().await.unwrap();
    let redaction = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO redactions
             (id, actor_id, category, case_reference, subject_type, subject_id, targets, affected)
         VALUES ($1, $2, 'privacy', 'T-1', 'article', $3, $4, $5)",
    )
    .bind(redaction)
    .bind(Uuid::now_v7())
    .bind(fixture.article)
    .bind(&targets)
    .bind(&affected)
    .execute(&mut *transaction)
    .await
    .unwrap();
    bind(&mut transaction, redaction).await;
    treat(&mut transaction, redaction, fixture.root, "redacted", None).await;
    assert_eq!(
        update_error(&mut transaction, &clear_summary(fixture.root, redaction)).await,
        RESTRICT_VIOLATION
    );
    drop(transaction);

    let (mut transaction, redaction) =
        bound_replay(&pool, fixture.article, &targets, &json!({})).await;
    treat(&mut transaction, redaction, fixture.root, "redacted", None).await;
    assert_eq!(
        update_error(&mut transaction, &clear_summary(fixture.root, redaction)).await,
        RESTRICT_VIOLATION
    );
    drop(transaction);

    let (mut transaction, redaction) =
        bound_replay(&pool, fixture.article, &targets, &affected).await;
    treat(&mut transaction, redaction, fixture.root, "redacted", None).await;
    let result = sqlx::query(AssertSqlSafe(clear_summary(fixture.root, redaction)))
        .execute(&mut *transaction)
        .await
        .unwrap();
    assert_eq!(result.rows_affected(), 1);
}

#[sqlx::test(migrations = "../migrations")]
async fn requires_an_actor_for_address_changes_without_the_system_reason(pool: PgPool) {
    let fixture = fixture(&pool, "address-actor").await;
    sqlx::query(
        "INSERT INTO article_addresses (language, slug, article_id)
         VALUES ('de', 'address-actor', $1), ('und', 'address-actor', $1), ('en', 'other', $1)",
    )
    .bind(fixture.article)
    .execute(&pool)
    .await
    .unwrap();
    let insert = |language: &'static str,
                  slug: &'static str,
                  reason: Option<&'static str>,
                  actor: Option<Uuid>| {
        sqlx::query(
            "INSERT INTO article_address_changes
                 (id, article_id, previous_language, previous_slug, language, slug,
                  claims_address, reason, actor_id)
             VALUES ($1, $2, 'en', 'address-actor', $3, $4, true, $5, $6)",
        )
        .bind(Uuid::now_v7())
        .bind(fixture.article)
        .bind(language)
        .bind(slug)
        .bind(reason)
        .bind(actor)
        .execute(&pool)
    };
    let system = Some("Removed for legal reasons");

    let without_reason = insert("de", "address-actor", None, None).await.unwrap_err();
    assert_eq!(error_code(&without_reason), CHECK_VIOLATION);
    let foreign_reason = insert("en", "other", Some("Better name"), None)
        .await
        .unwrap_err();
    assert_eq!(error_code(&foreign_reason), CHECK_VIOLATION);
    let undetermined = insert("und", "address-actor", None, Some(fixture.author))
        .await
        .unwrap_err();
    assert_eq!(error_code(&undetermined), CHECK_VIOLATION);
    insert("en", "other", system, None).await.unwrap();
    insert("de", "address-actor", None, Some(fixture.author))
        .await
        .unwrap();
}

#[sqlx::test(migrations = false)]
async fn hardens_databases_that_already_hold_redactions(pool: PgPool) {
    apply_migrations_before(&pool, HARDENED_REPLAY_MIGRATION).await;
    let fixture = fixture(&pool, "upgraded").await;
    let (mut transaction, redaction) = bound_transaction(&pool, fixture.article, &json!({})).await;
    treat(&mut transaction, redaction, fixture.root, "redacted", None).await;
    sqlx::query(AssertSqlSafe(clear_summary(fixture.root, redaction)))
        .execute(&mut *transaction)
        .await
        .unwrap();
    transaction.commit().await.unwrap();
    for (slug, reason, actor) in [
        ("neutral", "Removed for legal reasons", None),
        ("renamed", "Better name", Some(fixture.author)),
    ] {
        sqlx::query(
            "INSERT INTO article_addresses (language, slug, article_id) VALUES ('en', $1, $2)",
        )
        .bind(slug)
        .bind(fixture.article)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO article_address_changes
                 (id, article_id, previous_language, previous_slug, language, slug,
                  claims_address, reason, actor_id)
             VALUES ($1, $2, 'en', 'upgraded', 'en', $3, true, $4, $5)",
        )
        .bind(Uuid::now_v7())
        .bind(fixture.article)
        .bind(slug)
        .bind(reason)
        .bind(actor)
        .execute(&pool)
        .await
        .unwrap();
    }

    apply_all_migrations(&pool).await;

    let kept: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM redactions),
                (SELECT count(*) FROM article_address_changes),
                (SELECT count(*) FROM article_revisions WHERE summary_redacted)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(kept, (1, 2, 1));
    let (mut transaction, redaction) =
        bound_transaction_with_targets(&pool, fixture.article, &json!({})).await;
    treat(&mut transaction, redaction, fixture.head, "redacted", None).await;
    assert_eq!(
        update_error(&mut transaction, &clear_summary(fixture.head, redaction)).await,
        RESTRICT_VIOLATION
    );
}

#[sqlx::test(migrations = false)]
async fn keeps_existing_drafts_and_redactions_when_recording_cleared_presentation(pool: PgPool) {
    apply_migrations_before(&pool, CLEARED_PRESENTATION_MIGRATION).await;
    let fixture = fixture(&pool, "cleared").await;
    let mut transaction = pool.begin().await.unwrap();
    insert_redaction(&mut transaction, fixture.article, &json!({})).await;
    let draft = Uuid::now_v7();
    let document = head_document(fixture.old_id);
    sqlx::query(
        "INSERT INTO document_drafts
             (id, owner_id, kind, title, schema_version, document, document_bytes)
         VALUES ($1, $2, 'article', 'Title', 1, $3, $4)",
    )
    .bind(draft)
    .bind(fixture.author)
    .bind(&document)
    .bind(i32::try_from(document.to_string().len()).unwrap())
    .execute(&mut *transaction)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO article_drafts (draft_id, kind, owner_id, article_id, base_revision_id)
         VALUES ($1, 'article', $2, $3, $4)",
    )
    .bind(draft)
    .bind(fixture.author)
    .bind(fixture.article)
    .bind(fixture.head)
    .execute(&mut *transaction)
    .await
    .unwrap();
    transaction.commit().await.unwrap();

    apply_all_migrations(&pool).await;

    let generation: i64 =
        sqlx::query_scalar("SELECT redaction_generation FROM document_drafts WHERE id = $1")
            .bind(draft)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(generation, 0);
    let cleared: i64 = sqlx::query_scalar("SELECT count(*) FROM redaction_cleared_fields")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(cleared, 0);
    let error = sqlx::query("UPDATE document_drafts SET redaction_generation = -1")
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(error_code(&error), CHECK_VIOLATION);
    let error = sqlx::query(
        "INSERT INTO redaction_cleared_fields (subject_id, element_id, field, redaction_id)
         SELECT subject_id, $1, 'value', id FROM redactions",
    )
    .bind(fixture.old_id)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(error_code(&error), CHECK_VIOLATION);
}
