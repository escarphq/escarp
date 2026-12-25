// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use rhemon_core::document::{ClearedField, Id};
use serde_json::{Map, Value};
use sqlx::PgConnection;
use uuid::Uuid;

use super::models::Category;
use crate::articles::{NEUTRAL_ADDRESS_REASON, NEUTRAL_SLUG_PATTERN, UUID_PATTERN};

const ADDRESS_KEY: &str = "md5(article_id::text || ':' || language || ':' \
    || (extract(epoch FROM created_at) * 1000000)::bigint::text)::uuid";
const ADDRESSES_MIGRATION: i64 = 20_261_220_130_000;
const ADDRESS_IDS_MIGRATION: i64 = 20_261_221_140_000;

#[derive(sqlx::FromRow)]
pub(super) struct ArticleRow {
    pub(super) head_revision_id: Uuid,
    pub(super) language: String,
    pub(super) slug: String,
    pub(super) translation_group_id: Option<Uuid>,
}

#[derive(sqlx::FromRow)]
pub(super) struct RevisionInfo {
    pub(super) id: Uuid,
    pub(super) created_at: String,
    pub(super) has_summary: bool,
    pub(super) document_bytes: i32,
}

#[derive(sqlx::FromRow)]
pub(super) struct AddressInfo {
    pub(super) id: Uuid,
    pub(super) language: String,
    pub(super) slug: String,
    pub(super) redacted: bool,
    pub(super) key: Uuid,
}

#[derive(sqlx::FromRow)]
pub(super) struct StoredRedaction {
    pub(super) id: Uuid,
    pub(super) actor_id: Option<Uuid>,
    pub(super) category: String,
    pub(super) case_reference: String,
    pub(super) subject_type: String,
    pub(super) subject_id: Uuid,
    pub(super) targets: Value,
    pub(super) affected: Value,
    pub(super) replay_of: Option<Uuid>,
    pub(super) created_at: String,
    pub(super) written: bool,
    pub(super) redacted_revisions: i64,
    pub(super) remapped_revisions: i64,
}

#[derive(sqlx::FromRow)]
pub(super) struct TranslationRow {
    pub(super) article_id: Uuid,
    pub(super) source_revision_id: Option<Uuid>,
}

pub(super) struct NewRedaction<'a> {
    pub(super) id: Uuid,
    pub(super) actor: Uuid,
    pub(super) category: Category,
    pub(super) case_reference: &'a str,
    pub(super) article: Uuid,
    pub(super) targets: &'a Value,
    pub(super) affected: &'a Value,
}

pub(super) async fn find_article(
    connection: &mut PgConnection,
    article: Uuid,
) -> Result<Option<ArticleRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT head_revision_id, language, slug, translation_group_id FROM articles WHERE id = $1",
    )
    .bind(article)
    .fetch_optional(connection)
    .await
}

pub(super) async fn lock_article(
    connection: &mut PgConnection,
    article: Uuid,
) -> Result<Option<ArticleRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT head_revision_id, language, slug, translation_group_id
         FROM articles WHERE id = $1 FOR UPDATE",
    )
    .bind(article)
    .fetch_optional(connection)
    .await
}

pub(super) async fn find_existing(
    connection: &mut PgConnection,
    id: Uuid,
) -> Result<Option<StoredRedaction>, sqlx::Error> {
    sqlx::query_as(
        "SELECT redactions.id, redactions.actor_id, redactions.category,
                redactions.case_reference, redactions.subject_type, redactions.subject_id,
                redactions.targets, redactions.affected, redactions.replay_of,
                to_char(redactions.created_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                (redactions.replay_of IS NOT NULL
                    OR COALESCE(
                        (SELECT written_at IS NOT NULL FROM redaction_register_outbox
                         WHERE kind = 'redaction' AND entry_id = redactions.id),
                        false)
                ) AS written,
                (SELECT count(*) FROM redaction_revisions
                 WHERE redaction_id = redactions.id AND treatment = 'redacted')
                    AS redacted_revisions,
                (SELECT count(*) FROM redaction_revisions
                 WHERE redaction_id = redactions.id AND treatment = 'remapped')
                    AS remapped_revisions
         FROM redactions
         WHERE redactions.id = $1 OR redactions.replay_of = $1
         ORDER BY redactions.created_at
         LIMIT 1",
    )
    .bind(id)
    .fetch_optional(connection)
    .await
}

pub(super) async fn list_redactions(
    connection: &mut PgConnection,
    case_reference: Option<&str>,
    before: Option<Uuid>,
    limit: i64,
) -> Result<Vec<StoredRedaction>, sqlx::Error> {
    sqlx::query_as(
        "SELECT redactions.id, redactions.actor_id, redactions.category,
                redactions.case_reference, redactions.subject_type, redactions.subject_id,
                redactions.targets, redactions.affected, redactions.replay_of,
                to_char(redactions.created_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                (redactions.replay_of IS NOT NULL
                    OR COALESCE(
                        (SELECT written_at IS NOT NULL FROM redaction_register_outbox
                         WHERE kind = 'redaction' AND entry_id = redactions.id),
                        false)
                ) AS written,
                (SELECT count(*) FROM redaction_revisions
                 WHERE redaction_id = redactions.id AND treatment = 'redacted')
                    AS redacted_revisions,
                (SELECT count(*) FROM redaction_revisions
                 WHERE redaction_id = redactions.id AND treatment = 'remapped')
                    AS remapped_revisions
         FROM redactions
         WHERE redactions.id < COALESCE($1, 'ffffffff-ffff-ffff-ffff-ffffffffffff'::uuid)
           AND ($3::text IS NULL OR redactions.case_reference = $3)
         ORDER BY redactions.id DESC
         LIMIT $2",
    )
    .bind(before)
    .bind(limit)
    .bind(case_reference)
    .fetch_all(connection)
    .await
}

pub(super) async fn list_revisions(
    connection: &mut PgConnection,
    article: Uuid,
) -> Result<Vec<RevisionInfo>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id,
                to_char(created_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                (summary <> '' AND NOT summary_redacted) AS has_summary,
                document_bytes
         FROM article_revisions
         WHERE article_id = $1
         ORDER BY id",
    )
    .bind(article)
    .fetch_all(connection)
    .await
}

pub(super) async fn lock_revisions(
    connection: &mut PgConnection,
    revisions: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "SELECT id FROM article_revisions WHERE id = ANY($1) ORDER BY id FOR NO KEY UPDATE",
    )
    .bind(revisions)
    .fetch_all(connection)
    .await?;
    Ok(())
}

pub(super) async fn load_document(
    connection: &mut PgConnection,
    revision: Uuid,
) -> Result<Value, sqlx::Error> {
    sqlx::query_scalar("SELECT document FROM article_revisions WHERE id = $1")
        .bind(revision)
        .fetch_one(connection)
        .await
}

pub(super) async fn find_addresses(
    connection: &mut PgConnection,
    article: Uuid,
    ids: &[Uuid],
    lock: bool,
) -> Result<Vec<AddressInfo>, sqlx::Error> {
    let suffix = if lock { " FOR NO KEY UPDATE" } else { "" };
    let query = format!(
        "SELECT id, language, slug, redacted_at IS NOT NULL AS redacted, {ADDRESS_KEY} AS key
         FROM article_addresses WHERE article_id = $1 AND id = ANY($2)
         ORDER BY id{suffix}"
    );
    sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(article)
        .bind(ids)
        .fetch_all(connection)
        .await
}

pub(super) async fn lock_recorded_addresses(
    connection: &mut PgConnection,
    article: Uuid,
    ids: &[Uuid],
    keys: &[Uuid],
) -> Result<Vec<AddressInfo>, sqlx::Error> {
    let query = format!(
        "SELECT id, language, slug, redacted_at IS NOT NULL AS redacted, {ADDRESS_KEY} AS key
         FROM article_addresses
         WHERE article_id = $1 AND (id = ANY($2) OR {ADDRESS_KEY} = ANY($3))
         ORDER BY id FOR NO KEY UPDATE"
    );
    sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(article)
        .bind(ids)
        .bind(keys)
        .fetch_all(connection)
        .await
}

pub(super) async fn find_address_identity(
    connection: &mut PgConnection,
) -> Result<Value, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT COALESCE(
             jsonb_object_agg(
                 CASE version WHEN $1 THEN 'ids' ELSE 'keys' END,
                 to_char(installed_on AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')),
             '{}'::jsonb)
         FROM _sqlx_migrations WHERE version IN ($1, $2)",
    )
    .bind(ADDRESS_IDS_MIGRATION)
    .bind(ADDRESSES_MIGRATION)
    .fetch_one(connection)
    .await
}

pub(super) async fn lock_possible_addresses(
    connection: &mut PgConnection,
    article: Uuid,
    entry: Uuid,
) -> Result<Vec<AddressInfo>, sqlx::Error> {
    let query = format!(
        "SELECT id, language, slug, redacted_at IS NOT NULL AS redacted, {ADDRESS_KEY} AS key
         FROM article_addresses
         WHERE article_id = $1
           AND NOT (slug ~ $3 AND EXISTS (
                    SELECT 1 FROM article_address_changes AS changes
                    WHERE changes.article_id = $1
                      AND changes.slug = article_addresses.slug
                      AND changes.reason = $4))
           AND (NOT EXISTS (
                    SELECT 1 FROM redactions WHERE redactions.id = $2 OR redactions.replay_of = $2)
                OR EXISTS (
                    SELECT 1 FROM redactions
                    WHERE (redactions.id = $2 OR redactions.replay_of = $2)
                      AND jsonb_typeof(redactions.affected -> 'addresses') = 'array'
                      AND (redactions.affected -> 'addresses') ? article_addresses.id::text))
         ORDER BY id FOR NO KEY UPDATE"
    );
    sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(article)
        .bind(entry)
        .bind(NEUTRAL_SLUG_PATTERN)
        .bind(NEUTRAL_ADDRESS_REASON)
        .fetch_all(connection)
        .await
}

pub(super) async fn find_same_slug_addresses(
    connection: &mut PgConnection,
    article: Uuid,
    requested: &[Uuid],
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT other.id
         FROM article_addresses AS other
         WHERE other.article_id = $1
           AND other.redacted_at IS NULL
           AND NOT (other.id = ANY($2))
           AND other.slug IN (
               SELECT slug FROM article_addresses WHERE article_id = $1 AND id = ANY($2)
           )
         ORDER BY other.id",
    )
    .bind(article)
    .bind(requested)
    .fetch_all(connection)
    .await
}

pub(super) async fn find_reason_rows(
    connection: &mut PgConnection,
    article: Uuid,
    addresses: &[Uuid],
    reasons: &[Uuid],
    lock: bool,
) -> Result<Vec<Uuid>, sqlx::Error> {
    let suffix = if lock { " FOR NO KEY UPDATE" } else { "" };
    let query = format!(
        "SELECT article_address_changes.id
         FROM article_address_changes
         WHERE article_address_changes.article_id = $1
           AND article_address_changes.reason IS NOT NULL
           AND article_address_changes.reason <> $4
           AND NOT article_address_changes.reason_redacted
           AND (
               article_address_changes.id = ANY($3)
               OR EXISTS (
                   SELECT 1 FROM article_addresses
                   WHERE article_addresses.id = ANY($2)
                     AND article_addresses.article_id = $1
                     AND ((article_addresses.language, article_addresses.slug) IN (
                              (article_address_changes.language, article_address_changes.slug),
                              (article_address_changes.previous_language,
                               article_address_changes.previous_slug)))
               )
           )
         ORDER BY article_address_changes.id{suffix}"
    );
    sqlx::query_scalar(sqlx::AssertSqlSafe(query))
        .bind(article)
        .bind(addresses)
        .bind(reasons)
        .bind(NEUTRAL_ADDRESS_REASON)
        .fetch_all(connection)
        .await
}

pub(super) async fn count_known_reason_rows(
    connection: &mut PgConnection,
    article: Uuid,
    reasons: &[Uuid],
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM article_address_changes WHERE article_id = $1 AND id = ANY($2)",
    )
    .bind(article)
    .bind(reasons)
    .fetch_one(connection)
    .await
}

pub(super) async fn scan_revisions_holding(
    connection: &mut PgConnection,
    article: Uuid,
    excluded: &[Uuid],
    retired: &Value,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT article_revisions.id
         FROM article_revisions
         WHERE article_revisions.article_id = $1
           AND NOT (article_revisions.id = ANY($2))
           AND EXISTS (
               SELECT 1
               FROM regexp_matches(article_revisions.document::text, $4, 'g') AS found (match)
               WHERE $3::jsonb ? found.match[1]
           )
         ORDER BY article_revisions.id",
    )
    .bind(article)
    .bind(excluded)
    .bind(retired)
    .bind(UUID_PATTERN)
    .fetch_all(connection)
    .await
}

pub(super) async fn find_revisions_without(
    connection: &mut PgConnection,
    article: Uuid,
    elements: &[Uuid],
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT DISTINCT redaction_revisions.revision_id
         FROM redaction_revisions
         JOIN redacted_elements
             ON redacted_elements.redaction_id = redaction_revisions.redaction_id
         WHERE redacted_elements.subject_id = $1
           AND redacted_elements.element_id = ANY($2)
           AND redaction_revisions.treatment = 'redacted'
           AND redaction_revisions.head_mapping IS NULL",
    )
    .bind(article)
    .bind(elements)
    .fetch_all(connection)
    .await
}

pub(super) async fn find_replayed_images(
    connection: &mut PgConnection,
    revision: Uuid,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT DISTINCT images.id
         FROM redaction_revisions
         JOIN redactions ON redactions.id = redaction_revisions.redaction_id
         CROSS JOIN LATERAL jsonb_each_text(redaction_revisions.head_mapping)
             AS images (retired, id)
         WHERE redaction_revisions.revision_id = $1
           AND redactions.replay_of IS NOT NULL",
    )
    .bind(revision)
    .fetch_all(connection)
    .await
}

pub(super) async fn find_open_article_copies(
    connection: &mut PgConnection,
    article: Uuid,
    retired: &Value,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT articles.id
         FROM articles
         JOIN article_revisions ON article_revisions.id = articles.head_revision_id
         WHERE articles.id <> $1
           AND EXISTS (
               SELECT 1
               FROM regexp_matches(article_revisions.document::text, $3, 'g') AS found (match)
               WHERE $2::jsonb ? found.match[1]
           )
         ORDER BY articles.id",
    )
    .bind(article)
    .bind(retired)
    .bind(UUID_PATTERN)
    .fetch_all(connection)
    .await
}

pub(super) async fn find_open_profile_copies(
    connection: &mut PgConnection,
    retired: &Value,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT profile_documents.identity_id
         FROM profile_documents
         WHERE profile_documents.visibility = 'public'
           AND EXISTS (
               SELECT 1
               FROM regexp_matches(profile_documents.document::text, $2, 'g') AS found (match)
               WHERE $1::jsonb ? found.match[1]
           )
         ORDER BY profile_documents.identity_id",
    )
    .bind(retired)
    .bind(UUID_PATTERN)
    .fetch_all(connection)
    .await
}

pub(super) async fn find_translations(
    connection: &mut PgConnection,
    article: Uuid,
    group: Option<Uuid>,
) -> Result<Vec<TranslationRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT article_id, source_revision_id FROM (
             SELECT roots.article_id, roots.translation_source_revision_id AS source_revision_id
             FROM article_revisions AS roots
             JOIN article_revisions AS sources
                 ON sources.id = roots.translation_source_revision_id
             WHERE sources.article_id = $1 AND roots.parent_revision_id IS NULL
             UNION
             SELECT articles.id, NULL::uuid
             FROM articles
             WHERE $2::uuid IS NOT NULL
               AND articles.translation_group_id = $2
               AND articles.id <> $1
               AND NOT EXISTS (
                   SELECT 1 FROM article_revisions AS roots
                   JOIN article_revisions AS sources
                       ON sources.id = roots.translation_source_revision_id
                   WHERE roots.article_id = articles.id
                     AND roots.parent_revision_id IS NULL
                     AND sources.article_id = $1
               )
         ) AS translations
         ORDER BY article_id",
    )
    .bind(article)
    .bind(group)
    .fetch_all(connection)
    .await
}

pub(super) async fn insert_redaction(
    connection: &mut PgConnection,
    redaction: &NewRedaction<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO redactions
             (id, actor_id, category, case_reference, subject_type, subject_id, targets, affected,
              created_at)
         VALUES ($1, $2, $3, $4, 'article', $5, $6, $7,
                 GREATEST(
                     clock_timestamp(),
                     COALESCE(
                         (SELECT max(created_at) + interval '1 microsecond'
                          FROM redactions
                          WHERE subject_type = 'article' AND subject_id = $5),
                         '-infinity'::timestamptz)
                 ))",
    )
    .bind(redaction.id)
    .bind(redaction.actor)
    .bind(redaction.category.as_str())
    .bind(redaction.case_reference)
    .bind(redaction.article)
    .bind(redaction.targets)
    .bind(redaction.affected)
    .execute(&mut *connection)
    .await?;
    sqlx::query("SELECT set_config('rhemon.redaction_id', $1, true)")
        .bind(redaction.id.to_string())
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn insert_treatment(
    connection: &mut PgConnection,
    redaction: Uuid,
    revision: Uuid,
    treatment: &str,
    head_mapping: Option<&Map<String, Value>>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO redaction_revisions (redaction_id, revision_id, treatment, head_mapping)
         VALUES ($1, $2, $3, $4)",
    )
    .bind(redaction)
    .bind(revision)
    .bind(treatment)
    .bind(head_mapping.map(|mapping| Value::Object(mapping.clone())))
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn insert_retired_elements(
    connection: &mut PgConnection,
    redaction: Uuid,
    subject: Uuid,
    elements: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO redacted_elements (subject_id, element_id, redaction_id)
         SELECT $1, element, $2 FROM unnest($3::uuid[]) AS element",
    )
    .bind(subject)
    .bind(redaction)
    .bind(elements)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn insert_cleared_fields(
    connection: &mut PgConnection,
    redaction: Uuid,
    subject: Uuid,
    fields: &BTreeSet<(Id, ClearedField)>,
) -> Result<(), sqlx::Error> {
    if fields.is_empty() {
        return Ok(());
    }
    let (elements, names): (Vec<Uuid>, Vec<&str>) = fields
        .iter()
        .map(|(id, field)| (id.as_uuid(), field.as_str()))
        .unzip();
    sqlx::query(
        "INSERT INTO redaction_cleared_fields (subject_id, element_id, field, redaction_id)
         SELECT $1, cleared.element_id, cleared.field, $2
         FROM unnest($3::uuid[], $4::text[]) AS cleared (element_id, field)",
    )
    .bind(subject)
    .bind(redaction)
    .bind(&elements)
    .bind(&names)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn insert_markers(
    connection: &mut PgConnection,
    redaction: Uuid,
    subject: Uuid,
    elements: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO redaction_markers (subject_id, element_id, redaction_id)
         SELECT $1, element, $2 FROM unnest($3::uuid[]) AS element
         ON CONFLICT DO NOTHING",
    )
    .bind(subject)
    .bind(redaction)
    .bind(elements)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn redact_revision(
    connection: &mut PgConnection,
    redaction: Uuid,
    revision: Uuid,
    document: Option<&str>,
    redacts_summary: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE article_revisions
         SET document = COALESCE($3::jsonb, document),
             summary = CASE WHEN $4 THEN '' ELSE summary END,
             summary_redacted = summary_redacted OR $4,
             redacted_at = (SELECT created_at FROM redactions WHERE id = $2)
         WHERE id = $1",
    )
    .bind(revision)
    .bind(redaction)
    .bind(document)
    .bind(redacts_summary)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn remap_revision(
    connection: &mut PgConnection,
    revision: Uuid,
    document: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE article_revisions SET document = $2::jsonb WHERE id = $1")
        .bind(revision)
        .bind(document)
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn redact_addresses(
    connection: &mut PgConnection,
    redaction: Uuid,
    addresses: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE article_addresses
         SET redacted_at = (SELECT created_at FROM redactions WHERE id = $1)
         WHERE id = ANY($2)",
    )
    .bind(redaction)
    .bind(addresses)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn redact_address_reasons(
    connection: &mut PgConnection,
    reasons: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE article_address_changes SET reason = NULL, reason_redacted = true
         WHERE id = ANY($1)",
    )
    .bind(reasons)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn find_register_status(
    connection: &mut PgConnection,
    redaction: Uuid,
) -> Result<bool, sqlx::Error> {
    let written: Option<bool> = sqlx::query_scalar(
        "SELECT written_at IS NOT NULL FROM redaction_register_outbox
         WHERE kind = 'redaction' AND entry_id = $1",
    )
    .bind(redaction)
    .fetch_optional(connection)
    .await?;
    Ok(written.unwrap_or(false))
}

pub(super) async fn load_retired_elements(
    connection: &mut PgConnection,
    redaction: Uuid,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar("SELECT element_id FROM redacted_elements WHERE redaction_id = $1")
        .bind(redaction)
        .fetch_all(connection)
        .await
}

pub(super) async fn find_register_status_of(
    db: &sqlx::PgPool,
    redaction: Uuid,
) -> Result<bool, sqlx::Error> {
    let mut connection = db.acquire().await?;
    find_register_status(&mut connection, redaction).await
}

pub(super) struct NewReplay<'a> {
    pub(super) id: Uuid,
    pub(super) actor: Option<Uuid>,
    pub(super) category: &'a str,
    pub(super) case_reference: &'a str,
    pub(super) subject_type: &'a str,
    pub(super) subject_id: Uuid,
    pub(super) targets: &'a Value,
    pub(super) affected: &'a Value,
    pub(super) replay_of: Uuid,
}

pub(super) async fn insert_replay(
    connection: &mut PgConnection,
    replay: &NewReplay<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO redactions
             (id, actor_id, category, case_reference, subject_type, subject_id, targets,
              affected, replay_of, created_at)
         VALUES ($1, $2, $3, $4, $9, $5, $6, $7, $8,
                 GREATEST(
                     clock_timestamp(),
                     COALESCE(
                         (SELECT max(created_at) + interval '1 microsecond'
                          FROM redactions
                          WHERE subject_type = $9 AND subject_id = $5),
                         '-infinity'::timestamptz)
                 ))",
    )
    .bind(replay.id)
    .bind(replay.actor)
    .bind(replay.category)
    .bind(replay.case_reference)
    .bind(replay.subject_id)
    .bind(replay.targets)
    .bind(replay.affected)
    .bind(replay.replay_of)
    .bind(replay.subject_type)
    .execute(&mut *connection)
    .await?;
    sqlx::query("SELECT set_config('rhemon.redaction_id', $1, true)")
        .bind(replay.id.to_string())
        .execute(connection)
        .await?;
    Ok(())
}
