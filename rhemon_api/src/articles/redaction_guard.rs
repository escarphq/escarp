// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use rhemon_core::document::{
    ClearedField, Document, DocumentKind, Id, IdMapping, ValidationLevel, remap_ids,
};
use serde::Serialize;
use serde_json::Value;
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::{accounts::find_current_profile_document_value, error::ApiError};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct RedactionGeneration(i64);

impl RedactionGeneration {
    pub fn from_request(generation: Option<u64>) -> Self {
        Self(generation.map_or(0, |generation| {
            i64::try_from(generation).unwrap_or(i64::MAX)
        }))
    }

    pub fn get(self) -> i64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RedactionSubject {
    Article(Uuid),
    Profile(Uuid),
}

impl RedactionSubject {
    pub(crate) fn kind(self) -> &'static str {
        match self {
            Self::Article(_) => "article",
            Self::Profile(_) => "profile",
        }
    }

    pub(crate) fn id(self) -> Uuid {
        match self {
            Self::Article(id) | Self::Profile(id) => id,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RedactionGuardError {
    #[error("the document contains content that was removed by a redaction")]
    RedactedContent,
    #[error(
        "the document could not be checked for removed content after a restore and has to be \
         published again"
    )]
    UnresolvedDocument,
    #[error("the heading of the document was removed by a redaction")]
    RedactedTitle,
    #[error("the document contains a redaction marker that no redaction of the article created")]
    UnlistedMarker,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<RedactionGuardError> for ApiError {
    fn from(error: RedactionGuardError) -> Self {
        match error {
            RedactionGuardError::RedactedContent | RedactionGuardError::UnresolvedDocument => {
                Self::conflict("redacted_content", error)
            }
            RedactionGuardError::RedactedTitle => Self::conflict("redacted_title", error),
            RedactionGuardError::UnlistedMarker => {
                Self::invalid_request("invalid_redaction_marker", error)
            }
            RedactionGuardError::Database(error) => Self::internal(error),
        }
    }
}

pub(crate) fn reject_redacted_title(document: &Document) -> Result<(), RedactionGuardError> {
    let heading = document
        .node(document.root())
        .and_then(|root| root.children().first().copied());
    let is_redacted = heading.is_some_and(|heading| document.marker_owners().contains(&heading));
    if is_redacted && document.title_text().is_empty() {
        return Err(RedactionGuardError::RedactedTitle);
    }
    Ok(())
}

pub(crate) async fn check_redactions(
    connection: &mut PgConnection,
    subject: Uuid,
    document: &Document,
) -> Result<(), RedactionGuardError> {
    let positional = to_uuids(&document.positional_ids());
    let retired: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM redacted_elements
             WHERE subject_id = $1 AND element_id = ANY($2)
         )",
    )
    .bind(subject)
    .bind(&positional)
    .fetch_one(&mut *connection)
    .await?;
    if retired {
        return Err(RedactionGuardError::RedactedContent);
    }
    let owners = to_uuids(&document.marker_owners());
    if owners.is_empty() {
        return Ok(());
    }
    let listed: i64 = sqlx::query_scalar(
        "SELECT count(DISTINCT element_id) FROM redaction_markers
         WHERE subject_id = $1 AND element_id = ANY($2)",
    )
    .bind(subject)
    .bind(&owners)
    .fetch_one(connection)
    .await?;
    if usize::try_from(listed).ok() != Some(owners.len()) {
        return Err(RedactionGuardError::UnlistedMarker);
    }
    Ok(())
}

macro_rules! with_families {
    ($query:literal) => {
        concat!(
            "WITH families AS (
                 SELECT COALESCE(replay_of, id) AS family,
                        (extract(epoch FROM min(created_at)) * 1000000)::bigint AS generation
                 FROM redactions
                 WHERE subject_type = $1 AND subject_id = $2
                 GROUP BY 1
             ) ",
            $query
        )
    };
}

const ANY_ELEMENT: Uuid = Uuid::nil();

pub(crate) async fn find_redaction_generation(
    executor: impl PgExecutor<'_>,
    subject: RedactionSubject,
) -> Result<RedactionGeneration, sqlx::Error> {
    sqlx::query_scalar(with_families!(
        "SELECT COALESCE(max(generation), 0)::bigint FROM families"
    ))
    .bind(subject.kind())
    .bind(subject.id())
    .fetch_one(executor)
    .await
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ClearedFieldRecord {
    element: Id,
    field: ClearedField,
    generation: RedactionGeneration,
}

pub(crate) async fn find_cleared_fields(
    executor: impl PgExecutor<'_>,
    subject: RedactionSubject,
) -> Result<Vec<ClearedFieldRecord>, sqlx::Error> {
    let rows: Vec<(Uuid, String, i64)> = sqlx::query_as(with_families!(
        "SELECT DISTINCT cleared.element_id, cleared.field, families.generation
         FROM redaction_cleared_fields AS cleared
         JOIN redactions ON redactions.id = cleared.redaction_id
         JOIN families ON families.family = COALESCE(redactions.replay_of, redactions.id)
         WHERE cleared.subject_id = $2
         ORDER BY 1, 2, 3"
    ))
    .bind(subject.kind())
    .bind(subject.id())
    .fetch_all(executor)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(element, field, generation)| {
            Some(ClearedFieldRecord {
                element: Id::from(element),
                field: ClearedField::parse(&field)?,
                generation: RedactionGeneration(generation),
            })
        })
        .collect())
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct ClearedSet {
    fields: BTreeSet<(Id, ClearedField)>,
    anywhere: BTreeSet<ClearedField>,
}

impl ClearedSet {
    pub(crate) fn is_empty(&self) -> bool {
        self.fields.is_empty() && self.anywhere.is_empty()
    }

    pub(crate) fn within(
        &self,
        held: &BTreeSet<(Id, ClearedField)>,
    ) -> BTreeSet<(Id, ClearedField)> {
        held.iter()
            .filter(|entry| self.anywhere.contains(&entry.1) || self.fields.contains(entry))
            .copied()
            .collect()
    }
}

pub(crate) fn cleared_between(
    records: &[ClearedFieldRecord],
    known: RedactionGeneration,
    current: RedactionGeneration,
) -> ClearedSet {
    let mut cleared = ClearedSet::default();
    for record in records
        .iter()
        .filter(|record| record.generation > known && record.generation <= current)
    {
        if record.element.as_uuid() == ANY_ELEMENT {
            cleared.anywhere.insert(record.field);
        } else {
            cleared.fields.insert((record.element, record.field));
        }
    }
    cleared
}

pub(crate) fn cleared_after(
    records: &[ClearedFieldRecord],
    known: RedactionGeneration,
) -> ClearedSet {
    cleared_between(records, known, RedactionGeneration(i64::MAX))
}

pub(crate) fn cleared_columns(
    records: &[ClearedFieldRecord],
) -> (Vec<Uuid>, Vec<&'static str>, Vec<i64>) {
    let mut columns = (Vec::new(), Vec::new(), Vec::new());
    for record in records {
        columns.0.push(record.element.as_uuid());
        columns.1.push(record.field.as_str());
        columns.2.push(record.generation.get());
    }
    columns
}

pub(crate) fn clearing_any_element(
    mut fields: BTreeSet<(Id, ClearedField)>,
) -> BTreeSet<(Id, ClearedField)> {
    for field in [ClearedField::Name, ClearedField::Description] {
        fields.insert((Id::from(ANY_ELEMENT), field));
    }
    fields
}

pub(crate) async fn check_cleared_presentation(
    connection: &mut PgConnection,
    subject: RedactionSubject,
    document: &Document,
    requested: RedactionGeneration,
) -> Result<RedactionGeneration, RedactionGuardError> {
    let current = find_redaction_generation(&mut *connection, subject).await?;
    let generation = requested.min(current);
    let held = document.held_presentation();
    if held.is_empty() {
        return Ok(generation);
    }
    let cleared = cleared_after(
        &find_cleared_fields(&mut *connection, subject).await?,
        generation,
    )
    .within(&held);
    if cleared.is_empty() {
        return Ok(generation);
    }
    let head = find_current_document(connection, subject).await?;
    if document.reintroduces_presentation(head.as_ref(), &cleared) {
        return Err(RedactionGuardError::RedactedContent);
    }
    Ok(generation)
}

pub(crate) async fn find_current_document(
    connection: &mut PgConnection,
    subject: RedactionSubject,
) -> Result<Option<Document>, sqlx::Error> {
    let (stored, kind) = match subject {
        RedactionSubject::Article(article) => (
            find_head_document(connection, article).await?,
            DocumentKind::Article,
        ),
        RedactionSubject::Profile(identity) => (
            find_current_profile_document_value(connection, identity).await?,
            DocumentKind::Profile,
        ),
    };
    Ok(stored.and_then(|stored| {
        Document::from_value_with(stored, kind, ValidationLevel::Publication)
            .map(|validated| validated.document)
            .ok()
    }))
}

pub(crate) async fn check_profile_document_resolved(
    connection: &mut PgConnection,
    identity: Uuid,
) -> Result<(), RedactionGuardError> {
    let is_unresolved: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1
             FROM redactions
             JOIN profile_documents ON profile_documents.identity_id = redactions.subject_id
             WHERE redactions.subject_type = 'profile'
               AND redactions.subject_id = $1
               AND redactions.affected ->> 'unresolved_publication'
                   = to_char(profile_documents.published_at AT TIME ZONE 'UTC',
                             'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"'))",
    )
    .bind(identity)
    .fetch_one(connection)
    .await?;
    if is_unresolved {
        return Err(RedactionGuardError::UnresolvedDocument);
    }
    Ok(())
}

pub(crate) async fn copy_markers(
    connection: &mut PgConnection,
    from: Uuid,
    to: Uuid,
    document: &Document,
) -> Result<(), sqlx::Error> {
    let owners = to_uuids(&document.marker_owners());
    if owners.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO redaction_markers (subject_id, element_id, redaction_id)
         SELECT $2, element_id, redaction_id
         FROM redaction_markers
         WHERE subject_id = $1 AND element_id = ANY($3)
         ON CONFLICT DO NOTHING",
    )
    .bind(from)
    .bind(to)
    .bind(&owners)
    .execute(connection)
    .await?;
    Ok(())
}

pub(crate) async fn lock_subject_for_creation(
    connection: &mut PgConnection,
    article: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT 1 FROM articles WHERE id = $1 FOR KEY SHARE")
        .bind(article)
        .fetch_optional(connection)
        .await?;
    Ok(())
}

pub(crate) async fn load_stored_mappings(
    connection: &mut PgConnection,
    subject_type: &str,
    subject: Uuid,
) -> Result<Vec<IdMapping>, sqlx::Error> {
    let mappings: Vec<Value> = sqlx::query_scalar(
        "SELECT affected -> 'mapping' FROM redactions
         WHERE subject_type = $1 AND subject_id = $2
           AND jsonb_typeof(affected -> 'mapping') <> 'null'
         ORDER BY created_at, id",
    )
    .bind(subject_type)
    .bind(subject)
    .fetch_all(connection)
    .await?;
    mappings
        .iter()
        .map(|mapping| {
            parse_mapping(mapping)
                .ok_or_else(|| sqlx::Error::Decode("stored redaction mapping is invalid".into()))
        })
        .collect()
}

pub(crate) async fn apply_stored_mappings(
    connection: &mut PgConnection,
    article: Uuid,
    stored: Value,
) -> Result<Value, sqlx::Error> {
    let mappings = load_stored_mappings(connection, "article", article).await?;
    Ok(mappings
        .iter()
        .fold(stored, |document, mapping| remap_ids(&document, mapping)))
}

pub(crate) fn parse_mapping(value: &Value) -> Option<IdMapping> {
    let pairs = value
        .as_object()?
        .iter()
        .map(|(retired, fresh)| {
            let retired = retired.parse::<Id>().ok()?;
            let fresh = fresh.as_str()?.parse::<Id>().ok()?;
            Some((retired, fresh))
        })
        .collect::<Option<Vec<_>>>()?;
    IdMapping::from_pairs(pairs).ok()
}

pub(crate) const UUID_PATTERN: &str =
    "[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}";

#[derive(sqlx::FromRow)]
pub(crate) struct DraftRedaction {
    pub(crate) redaction_id: Uuid,
    pub(crate) holds_retired_id: bool,
    pub(crate) follows_draft: bool,
}

pub(crate) async fn find_redactions_holding_draft(
    connection: &mut PgConnection,
    subject_type: &str,
    subject: Uuid,
    draft: Uuid,
    saved_at_micros: i64,
) -> Result<Vec<DraftRedaction>, sqlx::Error> {
    let redacted: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM redacted_elements WHERE subject_id = $1)")
            .bind(subject)
            .fetch_one(&mut *connection)
            .await?;
    if !redacted {
        return Ok(Vec::new());
    }
    sqlx::query_as(
        "SELECT found.redaction_id,
                bool_or(found.holds_retired_id) AS holds_retired_id,
                bool_or(NOT found.holds_retired_id) AS follows_draft
         FROM (
             SELECT redacted_elements.redaction_id, true AS holds_retired_id
             FROM document_drafts
             CROSS JOIN LATERAL regexp_matches(document_drafts.document::text, $3, 'g')
                 AS found (match)
             JOIN redacted_elements
                 ON redacted_elements.subject_id = $2
                AND redacted_elements.element_id = found.match[1]::uuid
             WHERE document_drafts.id = $1
             UNION
             SELECT redactions.id, false
             FROM document_drafts
             JOIN redactions
                 ON redactions.subject_type = $4
                AND redactions.subject_id = $2
                AND redactions.created_at > 'epoch'::timestamptz + $5 * interval '1 microsecond'
             WHERE document_drafts.id = $1
               AND (
                   COALESCE(
                       (redactions.affected ->> 'root_style_removed')::boolean,
                       redactions.targets ->> 'elements' = 'all',
                       false
                   )
                   OR jsonb_path_exists(
                       document_drafts.document,
                       '$.nodes.* ? (@.type == \"connector\")',
                       '{}', true
                   )
               )
         ) AS found
         JOIN redactions ON redactions.id = found.redaction_id
         GROUP BY found.redaction_id, redactions.created_at
         ORDER BY redactions.created_at, found.redaction_id",
    )
    .bind(draft)
    .bind(subject)
    .bind(UUID_PATTERN)
    .bind(subject_type)
    .bind(saved_at_micros)
    .fetch_all(connection)
    .await
}

pub(crate) async fn may_draft_hold_redacted_content(
    connection: &mut PgConnection,
    subject_type: &str,
    subject: Uuid,
    draft: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(with_families!(
        ", draft AS (
             SELECT document::text AS document, document AS value, created_at, updated_at,
                    redacted_at, redaction_generation
             FROM document_drafts
             WHERE id = $3
         ),
         later AS (
             SELECT redactions.targets, redactions.affected
             FROM redactions
             JOIN draft ON redactions.created_at >= draft.created_at
             WHERE redactions.subject_type = $1 AND redactions.subject_id = $2
         ),
         removed AS (
             SELECT element_id::text AS identifier
             FROM redacted_elements
             WHERE subject_id = $2
             UNION
             SELECT related.identifier
             FROM later
             CROSS JOIN LATERAL jsonb_array_elements_text(
                 COALESCE(later.affected -> 'related_identifiers', '[]')
             ) AS related (identifier)
         )
         SELECT EXISTS (
             SELECT 1 FROM redactions WHERE subject_type = $1 AND subject_id = $2
         ) AND (
             EXISTS (
                 SELECT 1
                 FROM later
                 WHERE targets -> 'elements' = '\"all\"'::jsonb
                     OR affected ->> 'unresolved_publication' IS NOT NULL
                     OR COALESCE((affected ->> 'unresolved_revisions')::int8, 0) > 0
             ) OR EXISTS (
                 SELECT 1
                 FROM draft
                 CROSS JOIN LATERAL regexp_matches(draft.document, $4, 'g') AS found (match)
                 JOIN removed ON removed.identifier = found.match[1]
             ) OR EXISTS (
                 SELECT 1
                 FROM draft
                 JOIN redactions
                     ON redactions.subject_type = $1
                    AND redactions.subject_id = $2
                    AND redactions.created_at > draft.updated_at
                    AND redactions.created_at > COALESCE(draft.redacted_at, '-infinity')
                 WHERE jsonb_path_exists(
                     draft.value, '$.nodes.* ? (@.type == \"connector\")', '{}', true
                 )
             ) OR EXISTS (
                 SELECT 1
                 FROM draft
                 JOIN redaction_cleared_fields AS cleared ON cleared.subject_id = $2
                 JOIN redactions ON redactions.id = cleared.redaction_id
                 JOIN families ON families.family = COALESCE(redactions.replay_of, redactions.id)
                 WHERE families.generation > draft.redaction_generation
                   AND CASE
                       WHEN cleared.element_id = '00000000-0000-0000-0000-000000000000'
                       THEN EXISTS (
                           SELECT 1
                           FROM jsonb_each(draft.value -> 'nodes') AS node (id, value)
                           WHERE CASE WHEN cleared.field = 'name'
                               THEN node.value ? 'name'
                               ELSE node.value ->> 'type' = 'connector'
                           END
                       )
                       WHEN cleared.field = 'name'
                       THEN draft.value -> 'nodes' -> cleared.element_id::text ? 'name'
                       ELSE draft.value -> 'nodes' -> cleared.element_id::text ->> 'type'
                           = 'connector'
                   END
             )
         )"
    ))
    .bind(subject_type)
    .bind(subject)
    .bind(draft)
    .bind(UUID_PATTERN)
    .fetch_one(connection)
    .await
}

pub(crate) struct RedactionContext {
    pub(crate) retired: BTreeSet<Id>,
    pub(crate) mapping: IdMapping,
    pub(crate) retires_root_style: bool,
}

pub(crate) async fn load_redaction_context(
    connection: &mut PgConnection,
    redaction: Uuid,
    subject: Uuid,
) -> Result<Option<RedactionContext>, sqlx::Error> {
    let stored: Option<(Value, bool)> = sqlx::query_as(
        "SELECT affected -> 'mapping',
                COALESCE(
                    (affected ->> 'root_style_removed')::boolean,
                    targets ->> 'elements' = 'all',
                    false
                )
         FROM redactions WHERE id = $1 AND subject_id = $2",
    )
    .bind(redaction)
    .bind(subject)
    .fetch_optional(&mut *connection)
    .await?;
    let Some((mapping, retires_root_style)) = stored.and_then(|(mapping, retires_root_style)| {
        Some((parse_mapping(&mapping)?, retires_root_style))
    }) else {
        return Ok(None);
    };
    let retired: Vec<Uuid> = sqlx::query_scalar(
        "SELECT element_id FROM redacted_elements WHERE redaction_id = $1 AND subject_id = $2",
    )
    .bind(redaction)
    .bind(subject)
    .fetch_all(connection)
    .await?;
    Ok(Some(RedactionContext {
        retired: retired.into_iter().map(Id::from).collect(),
        mapping,
        retires_root_style,
    }))
}

pub(crate) async fn find_head_document(
    connection: &mut PgConnection,
    article: Uuid,
) -> Result<Option<Value>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT article_revisions.document
         FROM articles
         JOIN article_revisions ON article_revisions.id = articles.head_revision_id
         WHERE articles.id = $1",
    )
    .bind(article)
    .fetch_optional(connection)
    .await
}

pub(crate) async fn find_head_document_bytes(
    connection: &mut PgConnection,
    article: Uuid,
) -> Result<Option<i32>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT article_revisions.document_bytes
         FROM articles
         JOIN article_revisions ON article_revisions.id = articles.head_revision_id
         WHERE articles.id = $1",
    )
    .bind(article)
    .fetch_optional(connection)
    .await
}

pub async fn find_subject_of_revision(
    connection: &mut PgConnection,
    revision: Uuid,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar("SELECT article_id FROM article_revisions WHERE id = $1")
        .bind(revision)
        .fetch_optional(connection)
        .await
}

fn to_uuids(ids: &BTreeSet<Id>) -> Vec<Uuid> {
    ids.iter().map(|id| id.as_uuid()).collect()
}
