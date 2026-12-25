// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use rhemon_core::document::{
    CURRENT_SCHEMA_VERSION, Document, DocumentKind, DraftRewrite, DraftRewriteContext, DraftStep,
    Id, NodeKind, ValidationLevel, redaction_fallback_document, rewrite_draft,
};
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use super::{DraftId, DraftKind};
use crate::{
    accounts::IdentityId,
    accounts::{find_current_profile_document_bytes, find_current_profile_document_value},
    articles::{
        ClearedSet, DraftRedaction, RedactionContext, RedactionGeneration, RedactionSubject,
        UUID_PATTERN, cleared_after, cleared_between, cleared_columns, find_cleared_fields,
        find_current_document, find_head_document, find_head_document_bytes,
        find_redaction_generation, find_redactions_holding_draft, load_redaction_context,
    },
    document_reads::{DocumentReadPermit, DocumentReads, DocumentReadsBusy},
    media::{RetainedMedia, referenced_media, replace_draft_media},
};

const MAX_TITLE_CHARACTERS: usize = 300;

#[derive(Debug, thiserror::Error)]
pub enum DraftRewriteError {
    #[error(transparent)]
    Busy(#[from] DocumentReadsBusy),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, Default)]
pub struct RewrittenDrafts {
    pub rewritten: usize,
    pub markers: BTreeSet<Id>,
}

#[derive(sqlx::FromRow)]
struct DraftRow {
    owner_id: IdentityId,
    kind: String,
    document: Value,
    translation_source_revision_id: Option<Uuid>,
}

pub(crate) async fn find_drafts_of_article(
    connection: &mut PgConnection,
    article: Uuid,
    lock: bool,
) -> Result<Vec<DraftId>, sqlx::Error> {
    let query = if lock {
        "SELECT document_drafts.id
         FROM document_drafts
         JOIN article_drafts ON article_drafts.draft_id = document_drafts.id
         WHERE article_drafts.article_id = $1
            OR article_drafts.translation_source_revision_id IN (
                SELECT id FROM article_revisions WHERE article_id = $1
            )
         ORDER BY document_drafts.id
         FOR UPDATE OF document_drafts"
    } else {
        "SELECT document_drafts.id
         FROM document_drafts
         JOIN article_drafts ON article_drafts.draft_id = document_drafts.id
         WHERE article_drafts.article_id = $1
            OR article_drafts.translation_source_revision_id IN (
                SELECT id FROM article_revisions WHERE article_id = $1
            )
         ORDER BY document_drafts.id"
    };
    sqlx::query_scalar(query)
        .bind(article)
        .fetch_all(connection)
        .await
}

pub(crate) async fn find_drafts_of_profile(
    connection: &mut PgConnection,
    owner: IdentityId,
    lock: bool,
) -> Result<Vec<DraftId>, sqlx::Error> {
    let query = if lock {
        "SELECT document_drafts.id
         FROM document_drafts
         JOIN profile_drafts ON profile_drafts.draft_id = document_drafts.id
         WHERE profile_drafts.owner_id = $1
         ORDER BY document_drafts.id
         FOR UPDATE OF document_drafts"
    } else {
        "SELECT document_drafts.id
         FROM document_drafts
         JOIN profile_drafts ON profile_drafts.draft_id = document_drafts.id
         WHERE profile_drafts.owner_id = $1
         ORDER BY document_drafts.id"
    };
    sqlx::query_scalar(query)
        .bind(owner)
        .fetch_all(connection)
        .await
}

#[derive(Debug, Default, Clone)]
pub(crate) struct DraftScan {
    retired: Vec<Uuid>,
    attached_connectors: Vec<Uuid>,
    connected_ends: Vec<String>,
    unnamed: Vec<Uuid>,
    clears_all_names: bool,
    kept_root_style: Option<Value>,
}

impl DraftScan {
    pub(crate) fn new(
        retired: &BTreeSet<Id>,
        attached_connectors: &BTreeSet<Id>,
        connected_ends: &BTreeSet<Id>,
        unnamed: &BTreeSet<Id>,
        kept_root_style: Option<Value>,
    ) -> Self {
        Self {
            retired: retired.iter().map(|id| id.as_uuid()).collect(),
            attached_connectors: attached_connectors.iter().map(|id| id.as_uuid()).collect(),
            connected_ends: connected_ends.iter().map(ToString::to_string).collect(),
            unnamed: unnamed.iter().map(|id| id.as_uuid()).collect(),
            clears_all_names: false,
            kept_root_style,
        }
    }

    pub(crate) fn clearing_all_names(self, clears_all_names: bool) -> Self {
        Self {
            clears_all_names,
            ..self
        }
    }
}

pub(crate) fn root_style_of(head: Option<&Document>) -> Value {
    let root = head
        .and_then(|head| head.node(head.root()))
        .and_then(|root| serde_json::to_value(root).ok())
        .unwrap_or_else(|| Value::Object(serde_json::Map::new()));
    let extra = head.map_or_else(serde_json::Map::new, |head| head.extra().clone());
    serde_json::json!({ "extra": extra, "root": root })
}

pub(crate) async fn find_drafts_holding(
    connection: &mut PgConnection,
    drafts: &[DraftId],
    scan: &DraftScan,
    subject: RedactionSubject,
) -> Result<Vec<DraftId>, sqlx::Error> {
    if drafts.is_empty() || scan.retired.is_empty() {
        return Ok(Vec::new());
    }
    let cleared = find_cleared_fields(&mut *connection, subject).await?;
    let (cleared_elements, cleared_fields, cleared_generations) = cleared_columns(&cleared);
    let scanned_keys: Value = scan
        .retired
        .iter()
        .chain(&scan.attached_connectors)
        .map(|id| (id.to_string(), Value::Bool(true)))
        .collect::<serde_json::Map<_, _>>()
        .into();
    sqlx::query_scalar(
        "SELECT document_drafts.id
         FROM document_drafts
         WHERE document_drafts.id = ANY($1)
           AND (
               EXISTS (
                   SELECT 1
                   FROM regexp_matches(document_drafts.document::text, $3, 'g') AS found (match)
                   WHERE $2::jsonb ? found.match[1]
               )
               OR jsonb_path_exists(
                   document_drafts.document,
                   '$.nodes.* ? (@.type == \"connector\"
                       && (@.from.node == $ends[*] || @.to.node == $ends[*])
                       && (exists(@.keyvalue() ? (!(@.key == \"type\" || @.key == \"from\"
                               || @.key == \"to\" || @.key == \"route\" || @.key == \"stroke\"
                               || @.key == \"start\" || @.key == \"end\" || @.key == \"z\"
                               || @.key == \"frames\" || @.key == \"style\")))
                           || exists(@.from.keyvalue() ? (!(@.key == \"node\" || @.key == \"side\")))
                           || exists(@.to.keyvalue() ? (!(@.key == \"node\" || @.key == \"side\")))
                           || exists(@.stroke.keyvalue() ? (!(@.key == \"color\"
                               || @.key == \"width\" || @.key == \"line\")))))',
                   jsonb_build_object('ends', $5::jsonb),
                   true
               )
               OR EXISTS (
                   SELECT 1
                   FROM unnest($6::uuid[]) AS unnamed (id)
                   WHERE document_drafts.document -> 'nodes' -> unnamed.id::text ? 'name'
               )
               OR EXISTS (
                   SELECT 1
                   FROM unnest($8::uuid[], $9::text[], $10::bigint[])
                       AS cleared (element_id, field, generation)
                   WHERE cleared.generation > document_drafts.redaction_generation
                     AND CASE
                         WHEN cleared.element_id = '00000000-0000-0000-0000-000000000000'
                         THEN EXISTS (
                             SELECT 1
                             FROM jsonb_each(document_drafts.document -> 'nodes') AS node (id, value)
                             WHERE CASE WHEN cleared.field = 'name'
                                 THEN node.value ? 'name'
                                 ELSE node.value ->> 'type' = 'connector'
                             END
                         )
                         WHEN cleared.field = 'name'
                         THEN document_drafts.document -> 'nodes'
                             -> cleared.element_id::text ? 'name'
                         ELSE document_drafts.document -> 'nodes'
                             -> cleared.element_id::text ->> 'type' = 'connector'
                     END
               )
               OR $7 AND EXISTS (
                   SELECT 1
                   FROM jsonb_each(
                       CASE WHEN jsonb_typeof(document_drafts.document -> 'nodes') = 'object'
                           THEN document_drafts.document -> 'nodes'
                           ELSE '{}'::jsonb
                       END
                   ) AS node
                   WHERE jsonb_typeof(node.value) = 'object' AND node.value ? 'name'
               )
               OR $4::jsonb IS NOT NULL AND (
                   EXISTS (
                       SELECT 1
                       FROM jsonb_each(
                           document_drafts.document - 'schema' - 'root' - 'nodes' - 'sources'
                       ) AS field
                       WHERE $4::jsonb -> 'extra' -> field.key IS DISTINCT FROM field.value
                   )
                   OR EXISTS (
                       SELECT 1
                       FROM jsonb_each(
                           (document_drafts.document -> 'nodes'
                               -> (document_drafts.document ->> 'root'))
                               - 'type' - 'children' - 'layouts' - 'palette' - 'stylePresets'
                       ) AS field
                       WHERE $4::jsonb -> 'root' -> field.key IS DISTINCT FROM field.value
                   )
                   OR EXISTS (
                       SELECT 1
                       FROM unnest(ARRAY['palette', 'stylePresets']) AS list (field)
                       CROSS JOIN LATERAL jsonb_path_query(
                           document_drafts.document -> 'nodes'
                               -> (document_drafts.document ->> 'root') -> list.field,
                           'lax $[*]'
                       ) AS entry (value)
                       WHERE NOT EXISTS (
                           SELECT 1
                           FROM jsonb_path_query($4::jsonb -> 'root' -> list.field, 'lax $[*]')
                               AS kept (value)
                           WHERE kept.value = entry.value
                       )
                   )
                   OR EXISTS (
                       SELECT 1
                       FROM jsonb_each(
                           document_drafts.document -> 'nodes'
                               -> (document_drafts.document ->> 'root') -> 'layouts'
                       ) AS layout
                       CROSS JOIN LATERAL jsonb_each(
                           CASE WHEN layout.value ->> 'mode' = 'free'
                               THEN layout.value - 'mode' - 'width' - 'height' - 'paddingBottom'
                                   - 'columnGrid'
                               ELSE layout.value - 'mode'
                           END
                       ) AS field
                       WHERE $4::jsonb -> 'root' -> 'layouts' -> layout.key -> 'mode'
                               IS DISTINCT FROM layout.value -> 'mode'
                           OR $4::jsonb -> 'root' -> 'layouts' -> layout.key -> field.key
                               IS DISTINCT FROM field.value
                   )
                   OR EXISTS (
                       SELECT 1
                       FROM jsonb_each(
                           document_drafts.document -> 'nodes'
                               -> (document_drafts.document ->> 'root') -> 'layouts'
                       ) AS layout
                       CROSS JOIN LATERAL jsonb_each(
                           CASE WHEN layout.value ->> 'mode' = 'free'
                                   AND jsonb_typeof(layout.value -> 'columnGrid') = 'object'
                               THEN (layout.value -> 'columnGrid') - 'count' - 'gutter' - 'margin'
                               ELSE '{}'::jsonb
                           END
                       ) AS field
                       WHERE $4::jsonb -> 'root' -> 'layouts' -> layout.key -> 'mode'
                               IS DISTINCT FROM layout.value -> 'mode'
                           OR $4::jsonb -> 'root' -> 'layouts' -> layout.key -> 'columnGrid'
                               -> field.key IS DISTINCT FROM field.value
                   )
               )
           )
         ORDER BY document_drafts.id",
    )
    .bind(drafts)
    .bind(scanned_keys)
    .bind(UUID_PATTERN)
    .bind(&scan.kept_root_style)
    .bind(Value::from(scan.connected_ends.clone()))
    .bind(&scan.unnamed)
    .bind(scan.clears_all_names)
    .bind(&cleared_elements)
    .bind(&cleared_fields)
    .bind(&cleared_generations)
    .fetch_all(connection)
    .await
}

#[derive(Debug, Default)]
pub(crate) struct ReplayDrafts {
    pub(crate) rewritten: Vec<DraftId>,
    pub(crate) names_cleared: Vec<DraftId>,
}

impl ReplayDrafts {
    pub(crate) fn count(&self) -> usize {
        self.rewritten.len() + self.names_cleared.len()
    }
}

pub(crate) async fn find_drafts_to_replay(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    drafts: &[DraftId],
    scan: &DraftScan,
    subject: RedactionSubject,
) -> Result<ReplayDrafts, DraftRewriteError> {
    let holding = find_drafts_holding(connection, drafts, scan, subject).await?;
    if !scan.clears_all_names {
        return Ok(ReplayDrafts {
            rewritten: holding,
            names_cleared: Vec::new(),
        });
    }
    let held = find_drafts_holding(
        connection,
        drafts,
        &scan.clone().clearing_all_names(false),
        subject,
    )
    .await?;
    let named_only: Vec<DraftId> = holding
        .iter()
        .filter(|draft| !held.contains(draft))
        .copied()
        .collect();
    let unparseable = find_unparseable_drafts(connection, reads, &named_only).await?;
    let (names_cleared, rewritten) = holding
        .into_iter()
        .partition(|draft| unparseable.contains(draft));
    Ok(ReplayDrafts {
        rewritten,
        names_cleared,
    })
}

pub(crate) async fn clear_unreadable_draft_names(
    connection: &mut PgConnection,
    redaction: Uuid,
    drafts: &[DraftId],
) -> Result<usize, sqlx::Error> {
    if drafts.is_empty() {
        return Ok(0);
    }
    let cleared = sqlx::query(
        "UPDATE document_drafts
         SET document = jsonb_set(
                 document,
                 '{nodes}',
                 (
                     SELECT jsonb_object_agg(
                         node.key,
                         CASE WHEN jsonb_typeof(node.value) = 'object'
                             THEN node.value - 'name'
                             ELSE node.value
                         END
                     )
                     FROM jsonb_each(document -> 'nodes') AS node
                 )
             ),
             version = version + 1,
             redacted_version = version + 1,
             redacted_at = (SELECT created_at FROM redactions WHERE id = $2),
             updated_at = now()
         WHERE id = ANY($1)
           AND jsonb_typeof(document -> 'nodes') = 'object'
           AND document -> 'nodes' <> '{}'::jsonb",
    )
    .bind(drafts)
    .bind(redaction)
    .execute(connection)
    .await?;
    Ok(usize::try_from(cleared.rows_affected()).unwrap_or(usize::MAX))
}

pub(crate) async fn find_unparseable_drafts(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    drafts: &[DraftId],
) -> Result<Vec<DraftId>, DraftRewriteError> {
    let mut unparseable = Vec::new();
    for draft in drafts {
        let size: Option<(i32, String)> =
            sqlx::query_as("SELECT document_bytes, kind FROM document_drafts WHERE id = $1")
                .bind(draft)
                .fetch_optional(&mut *connection)
                .await?;
        let Some((size, kind)) = size else { continue };
        let _permit = reads
            .reserve(u64::try_from(size).unwrap_or(u64::MAX))
            .await?;
        let stored: Value =
            sqlx::query_scalar("SELECT document FROM document_drafts WHERE id = $1")
                .bind(draft)
                .fetch_one(&mut *connection)
                .await?;
        let kind = DraftKind::parse(&kind).unwrap_or(DraftKind::Article);
        let parsed = Document::from_value_with(
            stored,
            kind.document_kind(),
            rhemon_core::document::ValidationLevel::Draft,
        );
        if parsed.is_err() {
            unparseable.push(*draft);
        }
    }
    Ok(unparseable)
}

pub(crate) async fn rewrite_drafts_for_redaction(
    connection: &mut PgConnection,
    reads: Option<&DocumentReads>,
    redaction: Uuid,
    subject: Uuid,
    drafts: &[DraftId],
    context: &DraftRewriteContext<'_>,
) -> Result<RewrittenDrafts, DraftRewriteError> {
    let mut report = RewrittenDrafts::default();
    let records = if drafts.is_empty() {
        Vec::new()
    } else {
        find_cleared_fields(&mut *connection, subject_of(context.head.kind(), subject)).await?
    };
    for draft in drafts {
        let size: Option<(i32, RedactionGeneration)> = sqlx::query_as(
            "SELECT document_bytes, redaction_generation FROM document_drafts WHERE id = $1",
        )
        .bind(draft)
        .fetch_optional(&mut *connection)
        .await?;
        let Some((size, generation)) = size else {
            continue;
        };
        let _permit = match reads {
            Some(reads) => Some(
                reads
                    .reserve(u64::try_from(size).unwrap_or(u64::MAX))
                    .await?,
            ),
            None => None,
        };
        if let Some(owners) = rewrite_draft_row(
            connection,
            redaction,
            subject,
            *draft,
            context,
            DraftStep::ElementWise,
            &cleared_after(&records, generation),
        )
        .await?
        {
            report.rewritten += 1;
            report.markers.extend(owners);
        }
    }
    Ok(report)
}

async fn rewrite_draft_row(
    connection: &mut PgConnection,
    redaction: Uuid,
    subject: Uuid,
    draft: DraftId,
    context: &DraftRewriteContext<'_>,
    first_step: DraftStep,
    cleared: &ClearedSet,
) -> Result<Option<BTreeSet<Id>>, sqlx::Error> {
    let row: DraftRow = sqlx::query_as(
        "SELECT document_drafts.owner_id,
                document_drafts.kind,
                document_drafts.document,
                article_drafts.translation_source_revision_id
         FROM document_drafts
         LEFT JOIN article_drafts ON article_drafts.draft_id = document_drafts.id
         WHERE document_drafts.id = $1",
    )
    .bind(draft)
    .fetch_one(&mut *connection)
    .await?;
    let retained = match (
        DraftKind::parse(&row.kind),
        row.translation_source_revision_id,
    ) {
        (Some(DraftKind::Profile), _) => RetainedMedia::OwnProfileDocument,
        (_, Some(source)) => RetainedMedia::ArticleRevision(source),
        (_, None) => RetainedMedia::None,
    };
    let stored = Document::from_value_with(
        row.document.clone(),
        context.head.kind(),
        ValidationLevel::Draft,
    )
    .ok()
    .map(|validated| validated.document);
    let mut step = first_step;
    let rewrite = loop {
        let mut rewrite = rewrite_draft(&row.document, context, step);
        let held = cleared.within(&rewrite.document.held_presentation());
        rewrite.document = rewrite
            .document
            .without_reintroduced_presentation(Some(context.head), &held);
        if stored.as_ref() == Some(&rewrite.document)
            || serde_json::to_value(&rewrite.document).ok().as_ref() == Some(&row.document)
        {
            return Ok(None);
        }
        if matches!(rewrite.step, DraftStep::HeadReplacement) {
            attach_head_media(connection, draft, row.owner_id, &rewrite, retained).await?;
            break rewrite;
        }
        match attach_media(connection, draft, row.owner_id, &mut rewrite, retained).await {
            Ok(()) => break rewrite,
            Err(RewriteMediaError::Database(error)) => return Err(error),
            Err(RewriteMediaError::Unreferenceable) => {
                step = match rewrite.step {
                    DraftStep::ElementWise => DraftStep::Redaction,
                    _ => DraftStep::HeadReplacement,
                };
            }
        }
    };
    let existing_owners = stored
        .map(|document| document.marker_owners())
        .unwrap_or_default();
    let introduced: BTreeSet<Id> = rewrite
        .marker_owners
        .difference(&existing_owners)
        .copied()
        .collect();
    write_rewrite(connection, redaction, draft, &rewrite).await?;
    insert_draft_markers(connection, redaction, subject, &introduced).await?;
    Ok(Some(introduced))
}

async fn attach_head_media(
    connection: &mut PgConnection,
    draft: DraftId,
    owner: IdentityId,
    rewrite: &DraftRewrite,
    retained: RetainedMedia,
) -> Result<(), sqlx::Error> {
    use crate::media::MediaReferenceError;
    let mut media = referenced_media(&rewrite.document);
    loop {
        let unavailable =
            match replace_draft_media(connection, draft.as_uuid(), owner, &media, retained).await {
                Ok(()) => return Ok(()),
                Err(MediaReferenceError::Database(error)) => return Err(error),
                Err(
                    MediaReferenceError::Unavailable(id)
                    | MediaReferenceError::NotReady(id)
                    | MediaReferenceError::NotReleased(id),
                ) => id.as_uuid(),
            };
        let before = media.len();
        media.retain(|id| *id != unavailable);
        if media.len() == before {
            return Ok(());
        }
    }
}

enum RewriteMediaError {
    Unreferenceable,
    Database(sqlx::Error),
}

async fn attach_media(
    connection: &mut PgConnection,
    draft: DraftId,
    owner: IdentityId,
    rewrite: &mut DraftRewrite,
    retained: RetainedMedia,
) -> Result<(), RewriteMediaError> {
    use crate::media::MediaReferenceError;
    loop {
        let media = referenced_media(&rewrite.document);
        let unavailable =
            match replace_draft_media(connection, draft.as_uuid(), owner, &media, retained).await {
                Ok(()) => return Ok(()),
                Err(MediaReferenceError::Database(error)) => {
                    return Err(RewriteMediaError::Database(error));
                }
                Err(
                    MediaReferenceError::Unavailable(id)
                    | MediaReferenceError::NotReady(id)
                    | MediaReferenceError::NotReleased(id),
                ) => id,
            };
        if !rewrite.remove_background(Id::from(unavailable.as_uuid())) {
            return Err(RewriteMediaError::Unreferenceable);
        }
    }
}

async fn write_rewrite(
    connection: &mut PgConnection,
    redaction: Uuid,
    draft: DraftId,
    rewrite: &DraftRewrite,
) -> Result<(), sqlx::Error> {
    let encoded = serde_json::to_string(&rewrite.document)
        .map_err(|error| sqlx::Error::Encode(Box::new(error)))?;
    let bytes =
        i32::try_from(encoded.len()).map_err(|error| sqlx::Error::Encode(Box::new(error)))?;
    let schema_version = i32::try_from(CURRENT_SCHEMA_VERSION)
        .map_err(|error| sqlx::Error::Encode(Box::new(error)))?;
    let title: String = rewrite
        .document
        .title_text()
        .chars()
        .take(MAX_TITLE_CHARACTERS)
        .collect();
    sqlx::query(
        "UPDATE document_drafts
         SET document = $2::jsonb,
             schema_version = $3,
             document_bytes = $4,
             title = $5,
             version = version + 1,
             redacted_version = version + 1,
             redacted_at = (SELECT created_at FROM redactions WHERE id = $6),
             updated_at = now()
         WHERE id = $1",
    )
    .bind(draft)
    .bind(&encoded)
    .bind(schema_version)
    .bind(bytes)
    .bind(&title)
    .bind(redaction)
    .execute(connection)
    .await?;
    Ok(())
}

async fn insert_draft_markers(
    connection: &mut PgConnection,
    redaction: Uuid,
    subject: Uuid,
    owners: &BTreeSet<Id>,
) -> Result<(), sqlx::Error> {
    if owners.is_empty() {
        return Ok(());
    }
    let owners: Vec<Uuid> = owners.iter().map(|id| id.as_uuid()).collect();
    sqlx::query(
        "INSERT INTO redaction_markers (subject_id, element_id, redaction_id)
         SELECT $1, owner, $2 FROM unnest($3::uuid[]) AS owner
         ON CONFLICT DO NOTHING",
    )
    .bind(subject)
    .bind(redaction)
    .bind(&owners)
    .execute(connection)
    .await?;
    Ok(())
}

pub(crate) async fn heal_stale_draft(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    draft: DraftId,
    subject: Uuid,
    kind: DraftKind,
) -> Result<bool, DraftRewriteError> {
    let redaction_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM redactions WHERE subject_type = $1 AND subject_id = $2",
    )
    .bind(kind.as_str())
    .bind(subject)
    .fetch_one(&mut *connection)
    .await?;
    let saved_at = find_draft_saved_at(connection, draft).await?;
    let mut permit: Option<DocumentReadPermit> = None;
    let mut head: Option<(Document, DraftStep)> = None;
    let mut healed = false;
    let mut settled = BTreeSet::new();
    for _ in 0..=redaction_count.saturating_mul(2) {
        let redactions: Vec<DraftRedaction> = find_redactions_holding_draft(
            connection,
            kind.as_str(),
            subject,
            draft.as_uuid(),
            saved_at,
        )
        .await?
        .into_iter()
        .filter(|found| !settled.contains(&found.redaction_id))
        .collect();
        if redactions.is_empty() {
            break;
        }
        if permit.is_none() {
            permit = Some(reserve_draft_and_head(connection, reads, draft, subject, kind).await?);
        }
        let Some((redaction, stored)) =
            first_redaction_holding_draft(connection, draft, kind, subject, &redactions).await?
        else {
            break;
        };
        if head.is_none() {
            head = Some(load_heal_head(connection, subject, kind).await?);
        }
        let Some((head, first_step)) = &head else {
            break;
        };
        let context = DraftRewriteContext {
            head,
            retired: &stored.retired,
            mapping: &stored.mapping,
            retires_root_style: stored.retires_root_style,
            attached_connectors: &BTreeSet::new(),
            connected_ends: &BTreeSet::new(),
            unnamed: &BTreeSet::new(),
            clears_all_names: false,
        };
        let rewritten = rewrite_draft_row(
            connection,
            redaction,
            subject,
            draft,
            &context,
            *first_step,
            &ClearedSet::default(),
        )
        .await?;
        if rewritten.is_some() {
            healed = true;
        } else {
            settled.insert(redaction);
        }
    }
    Ok(healed)
}

async fn find_draft_saved_at(
    connection: &mut PgConnection,
    draft: DraftId,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT (extract(epoch FROM GREATEST(updated_at, COALESCE(redacted_at, '-infinity')))
                 * 1000000)::bigint
         FROM document_drafts
         WHERE id = $1",
    )
    .bind(draft.as_uuid())
    .fetch_one(connection)
    .await
}

async fn reserve_draft_and_head<'a>(
    connection: &mut PgConnection,
    reads: &'a DocumentReads,
    draft: DraftId,
    subject: Uuid,
    kind: DraftKind,
) -> Result<DocumentReadPermit<'a>, DraftRewriteError> {
    let draft_bytes: i32 =
        sqlx::query_scalar("SELECT document_bytes FROM document_drafts WHERE id = $1")
            .bind(draft)
            .fetch_one(&mut *connection)
            .await?;
    let head_bytes = match kind {
        DraftKind::Article => find_head_document_bytes(connection, subject).await?,
        DraftKind::Profile => find_current_profile_document_bytes(connection, subject).await?,
    };
    let stored_bytes = i64::from(draft_bytes) + i64::from(head_bytes.unwrap_or(0));
    Ok(reads
        .reserve(u64::try_from(stored_bytes).unwrap_or(u64::MAX))
        .await?)
}

async fn first_redaction_holding_draft(
    connection: &mut PgConnection,
    draft: DraftId,
    kind: DraftKind,
    subject: Uuid,
    redactions: &[DraftRedaction],
) -> Result<Option<(Uuid, RedactionContext)>, sqlx::Error> {
    let document = load_draft_document(connection, draft, kind).await?;
    let positional = document.as_ref().map(Document::positional_ids);
    for found in redactions {
        let Some(context) = load_redaction_context(connection, found.redaction_id, subject).await?
        else {
            continue;
        };
        let holds_retired_id = found.holds_retired_id
            && positional
                .as_ref()
                .is_none_or(|positional| !positional.is_disjoint(&context.retired));
        let holds_removed_presentation = found.follows_draft
            && document.as_ref().is_some_and(|document| {
                context.retires_root_style && document.holds_root_style()
                    || document
                        .nodes()
                        .values()
                        .any(|node| matches!(node.kind, NodeKind::Connector(_)))
            });
        if holds_retired_id || holds_removed_presentation {
            return Ok(Some((found.redaction_id, context)));
        }
    }
    Ok(None)
}

async fn load_heal_head(
    connection: &mut PgConnection,
    subject: Uuid,
    kind: DraftKind,
) -> Result<(Document, DraftStep), sqlx::Error> {
    let stored = match kind {
        DraftKind::Article => find_head_document(connection, subject).await?,
        DraftKind::Profile => find_current_profile_document_value(connection, subject).await?,
    };
    let parsed = stored.and_then(|stored| {
        Document::from_value_with(stored, kind.document_kind(), ValidationLevel::Publication).ok()
    });
    match parsed {
        Some(validated) => Ok((validated.document, DraftStep::ElementWise)),
        None => redaction_fallback_document(kind.document_kind())
            .map(|document| (document, DraftStep::Redaction))
            .map_err(|error| sqlx::Error::Decode(Box::new(error))),
    }
}

async fn load_draft_document(
    connection: &mut PgConnection,
    draft: DraftId,
    kind: DraftKind,
) -> Result<Option<Document>, sqlx::Error> {
    let stored: Value = sqlx::query_scalar("SELECT document FROM document_drafts WHERE id = $1")
        .bind(draft)
        .fetch_one(connection)
        .await?;
    Ok(
        Document::from_value_with(stored, kind.document_kind(), ValidationLevel::Draft)
            .ok()
            .map(|validated| validated.document),
    )
}

fn subject_of(kind: DocumentKind, subject: Uuid) -> RedactionSubject {
    match kind {
        DocumentKind::Article => RedactionSubject::Article(subject),
        DocumentKind::Profile => RedactionSubject::Profile(subject),
    }
}

pub(crate) async fn find_stale_presentation(
    connection: &mut PgConnection,
    subject: RedactionSubject,
    document: &Document,
    cleared: &ClearedSet,
) -> Result<Option<Document>, sqlx::Error> {
    let held = cleared.within(&document.held_presentation());
    if held.is_empty() {
        return Ok(None);
    }
    let head = find_current_document(connection, subject).await?;
    if !document.reintroduces_presentation(head.as_ref(), &held) {
        return Ok(None);
    }
    Ok(Some(
        document.without_reintroduced_presentation(head.as_ref(), &held),
    ))
}

pub(crate) async fn heal_stale_presentation(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    draft: DraftId,
    subject: Uuid,
    kind: DraftKind,
) -> Result<bool, DraftRewriteError> {
    let redaction_subject = subject_of(kind.document_kind(), subject);
    let current = find_redaction_generation(&mut *connection, redaction_subject).await?;
    let stored: RedactionGeneration =
        sqlx::query_scalar("SELECT redaction_generation FROM document_drafts WHERE id = $1")
            .bind(draft)
            .fetch_one(&mut *connection)
            .await?;
    let cleared = cleared_between(
        &find_cleared_fields(&mut *connection, redaction_subject).await?,
        stored,
        current,
    );
    if cleared.is_empty() {
        return Ok(false);
    }
    let _permit = reserve_draft_and_head(connection, reads, draft, subject, kind).await?;
    let Some(document) = load_draft_document(connection, draft, kind).await? else {
        return Ok(false);
    };
    let Some(cleaned) =
        find_stale_presentation(connection, redaction_subject, &document, &cleared).await?
    else {
        return Ok(false);
    };
    write_healed_presentation(connection, draft, redaction_subject, &cleaned, current).await?;
    Ok(true)
}

async fn write_healed_presentation(
    connection: &mut PgConnection,
    draft: DraftId,
    subject: RedactionSubject,
    document: &Document,
    generation: RedactionGeneration,
) -> Result<(), sqlx::Error> {
    let encoded =
        serde_json::to_string(document).map_err(|error| sqlx::Error::Encode(Box::new(error)))?;
    let bytes =
        i32::try_from(encoded.len()).map_err(|error| sqlx::Error::Encode(Box::new(error)))?;
    let schema_version = i32::try_from(CURRENT_SCHEMA_VERSION)
        .map_err(|error| sqlx::Error::Encode(Box::new(error)))?;
    sqlx::query(
        "UPDATE document_drafts
         SET document = $2::jsonb,
             document_bytes = $3,
             redaction_generation = $4,
             schema_version = $7,
             version = version + 1,
             redacted_version = version + 1,
             redacted_at = (
                 SELECT max(created_at) FROM redactions
                 WHERE subject_type = $5 AND subject_id = $6
             ),
             updated_at = now()
         WHERE id = $1",
    )
    .bind(draft)
    .bind(&encoded)
    .bind(bytes)
    .bind(generation)
    .bind(subject.kind())
    .bind(subject.id())
    .bind(schema_version)
    .execute(connection)
    .await?;
    Ok(())
}
