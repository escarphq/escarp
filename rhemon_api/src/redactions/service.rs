// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use rhemon_core::document::{
    ClearedPresentation, Document, DraftRewriteContext, Id, IdMapping, RedactionTargets,
    redact_with_cleared, remap_ids,
};
use serde_json::{Map, Value, json};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    errors::RedactionError,
    models::{
        ArticleTargets, CountsResponse, DraftPreview, DryRunResponse, ExecutionResponse,
        OpenCopies, RedactionRequest, RevisionPreview, TranslationToReview,
    },
    plan::{
        DocumentChange, Plan, Treatment, compute_plan, find_related_identifiers,
        find_renamed_elements, map_redact_error, read_revision, selected_revisions,
    },
    register::enqueue_redaction_entry,
    repository::{self, ArticleRow, NewRedaction, StoredRedaction},
};
use crate::{
    accounts::IdentityId,
    articles::{RedactionSubject, advance_served_content, derive_preview},
    audit::{AuditEvent, record_audit_event},
    document_reads::DocumentReads,
    drafts::{
        DraftRewriteError, find_drafts_holding, find_drafts_of_article, find_unparseable_drafts,
        rewrite_drafts_for_redaction,
    },
    media::{MediaId, lock_media, remove_media_in_transaction},
    permissions::{Permission, authorize_in_transaction},
};

const REMAP_COPIES: u64 = 6;

pub(super) enum Outcome {
    DryRun(Box<DryRunResponse>),
    Created(Box<ExecutionResponse>),
    Replayed(Box<ExecutionResponse>),
}

impl From<DraftRewriteError> for RedactionError {
    fn from(error: DraftRewriteError) -> Self {
        match error {
            DraftRewriteError::Busy(busy) => Self::Busy(busy),
            DraftRewriteError::Database(error) => Self::Database(error),
        }
    }
}

struct AddressPlan {
    addresses: Vec<Uuid>,
    keys: Vec<Uuid>,
    reasons: Vec<Uuid>,
}

pub(super) async fn redact_article(
    db: &PgPool,
    reads: &DocumentReads,
    actor: IdentityId,
    request: RedactionRequest,
) -> Result<Outcome, RedactionError> {
    if request.dry_run {
        return preview(db, reads, &request)
            .await
            .map(Box::new)
            .map(Outcome::DryRun);
    }
    let mut connection = db.acquire().await?;
    if let Some(stored) = repository::find_existing(&mut connection, request.id).await? {
        return replay(&mut connection, &request, stored).await;
    }
    drop(connection);
    if !request.confirmed || request.dry_run_digest.is_none() {
        return Err(RedactionError::ConfirmationRequired);
    }
    execute(db, reads, actor, &request).await
}

async fn replay(
    connection: &mut PgConnection,
    request: &RedactionRequest,
    stored: StoredRedaction,
) -> Result<Outcome, RedactionError> {
    let same_request = stored.subject_type == "article"
        && stored.subject_id == request.article
        && stored.category == request.category.as_str()
        && stored.case_reference == request.case_reference
        && stored.targets == request.targets.to_value();
    if !same_request {
        return Err(RedactionError::IdConflict);
    }
    let retired = repository::load_retired_elements(connection, stored.id).await?;
    let retired_json = Value::Object(
        retired
            .iter()
            .map(|id| (id.to_string(), Value::Bool(true)))
            .collect(),
    );
    let response = ExecutionResponse {
        id: request.id,
        affected: CountsResponse {
            redacted_revisions: usize::try_from(stored.redacted_revisions).unwrap_or(0),
            remapped_revisions: usize::try_from(stored.remapped_revisions).unwrap_or(0),
            drafts: count_of(&stored.affected, "drafts"),
            addresses: length_of(&stored.affected, "addresses"),
            address_change_reasons: length_of(&stored.affected, "address_change_reasons"),
        },
        media_ids: uuids_of(&stored.affected, "media_ids"),
        removed_media_ids: uuids_of(&stored.affected, "media"),
        register: if stored.written { "written" } else { "pending" },
        open_copies: find_open_copies(connection, request.article, &retired_json).await?,
    };
    Ok(Outcome::Replayed(Box::new(response)))
}

fn count_of(value: &Value, key: &str) -> usize {
    value
        .get(key)
        .and_then(Value::as_u64)
        .and_then(|count| usize::try_from(count).ok())
        .unwrap_or(0)
}

fn length_of(value: &Value, key: &str) -> usize {
    value.get(key).and_then(Value::as_array).map_or(0, Vec::len)
}

pub(super) fn uuids_of(value: &Value, key: &str) -> Vec<Uuid> {
    value
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| item.as_str().and_then(|text| Uuid::try_parse(text).ok()))
        .collect()
}

pub(super) async fn find_open_copies(
    connection: &mut PgConnection,
    article: Uuid,
    retired: &Value,
) -> Result<OpenCopies, sqlx::Error> {
    if retired.as_object().is_none_or(Map::is_empty) {
        return Ok(OpenCopies {
            articles: Vec::new(),
            profiles: Vec::new(),
        });
    }
    Ok(OpenCopies {
        articles: repository::find_open_article_copies(connection, article, retired).await?,
        profiles: repository::find_open_profile_copies(connection, retired).await?,
    })
}

async fn resolve_addresses(
    connection: &mut PgConnection,
    article_id: Uuid,
    article: &ArticleRow,
    targets: &ArticleTargets,
    lock: bool,
) -> Result<AddressPlan, RedactionError> {
    let requested: Vec<Uuid> = targets.addresses.iter().copied().collect();
    let infos = repository::find_addresses(connection, article_id, &requested, lock).await?;
    if infos.len() != requested.len() {
        return Err(RedactionError::NotFound);
    }
    if infos
        .iter()
        .any(|info| info.language == article.language && info.slug == article.slug)
    {
        return Err(RedactionError::RequiresEdit);
    }
    let (addresses, keys): (Vec<Uuid>, Vec<Uuid>) = infos
        .iter()
        .filter(|info| !info.redacted)
        .map(|info| (info.id, info.key))
        .unzip();
    let requested_reasons: Vec<Uuid> = targets.address_change_reasons.iter().copied().collect();
    let known =
        repository::count_known_reason_rows(connection, article_id, &requested_reasons).await?;
    if usize::try_from(known).ok() != Some(requested_reasons.len()) {
        return Err(RedactionError::NotFound);
    }
    let reasons =
        repository::find_reason_rows(connection, article_id, &addresses, &requested_reasons, lock)
            .await?;
    Ok(AddressPlan {
        addresses,
        keys,
        reasons,
    })
}

async fn preview(
    db: &PgPool,
    reads: &DocumentReads,
    request: &RedactionRequest,
) -> Result<DryRunResponse, RedactionError> {
    let mut transaction = db
        .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .await?;
    let article = repository::find_article(&mut transaction, request.article)
        .await?
        .ok_or(RedactionError::NotFound)?;
    resolve_addresses(
        &mut transaction,
        request.article,
        &article,
        &request.targets,
        false,
    )
    .await?;
    let requested_addresses: Vec<Uuid> = request.targets.addresses.iter().copied().collect();
    let same_slug_addresses = repository::find_same_slug_addresses(
        &mut transaction,
        request.article,
        &requested_addresses,
    )
    .await?;
    let plan = compute_plan(
        &mut transaction,
        reads,
        request.article,
        &article,
        &request.targets,
        true,
    )
    .await?;
    let drafts = find_drafts_of_article(&mut transaction, request.article, false).await?;
    let holding = find_drafts_holding(
        &mut transaction,
        &drafts,
        &plan.draft_scan,
        RedactionSubject::Article(request.article),
    )
    .await?;
    let unparseable = find_unparseable_drafts(&mut transaction, reads, &holding)
        .await?
        .len();
    let open_copies =
        find_open_copies(&mut transaction, request.article, &plan.retired_json()).await?;
    let translations = repository::find_translations(
        &mut transaction,
        request.article,
        article.translation_group_id,
    )
    .await?;
    let selected = revision_selection(&mut transaction, &article, request).await?;
    let renamed_elements =
        find_renamed_elements(&mut transaction, reads, request.article, &plan.retired).await?;
    transaction.commit().await?;

    let head_remapped_only = plan
        .head_plan()
        .is_some_and(|head| head.treatment == Some(Treatment::Remapped));
    Ok(DryRunResponse {
        dry_run_digest: plan.digest.clone(),
        revisions: plan
            .revisions
            .iter()
            .map(|revision| RevisionPreview {
                id: revision.id,
                created_at: revision.created_at.clone(),
                treatment: revision.treatment.map(Treatment::as_str),
                has_summary: revision.has_summary,
                redacts_summary: revision.redacts_summary,
                elements: revision
                    .digests
                    .iter()
                    .map(|digest| super::models::ElementDigest {
                        id: digest.id.clone(),
                        digest: digest.digest.clone(),
                    })
                    .collect(),
            })
            .collect(),
        head_not_selected_but_holds_target: head_remapped_only,
        drafts: DraftPreview {
            drafts: holding.len(),
            unparseable_drafts: unparseable,
        },
        media_ids: plan.media.iter().copied().collect(),
        implied_sources: plan
            .implied_sources
            .iter()
            .map(ToString::to_string)
            .collect(),
        connectors_to_review: plan
            .attached_connectors
            .iter()
            .map(ToString::to_string)
            .collect(),
        renamed_elements,
        open_copies,
        same_slug_addresses,
        translations_to_review: translations
            .into_iter()
            .map(|translation| TranslationToReview {
                article_id: translation.article_id,
                source_revision_selected: translation
                    .source_revision_id
                    .is_some_and(|revision| selected.contains(&revision)),
                source_revision_id: translation.source_revision_id,
            })
            .collect(),
    })
}

async fn revision_selection(
    connection: &mut PgConnection,
    article: &ArticleRow,
    request: &RedactionRequest,
) -> Result<BTreeSet<Uuid>, RedactionError> {
    let infos = repository::list_revisions(connection, request.article).await?;
    selected_revisions(&infos, article.head_revision_id, &request.targets)
}

async fn execute(
    db: &PgPool,
    reads: &DocumentReads,
    actor: IdentityId,
    request: &RedactionRequest,
) -> Result<Outcome, RedactionError> {
    let mut transaction = db.begin().await?;
    authorize_in_transaction(&mut transaction, actor, &[Permission::ContentRedact]).await?;
    if !request.targets.media.is_empty() {
        authorize_in_transaction(&mut transaction, actor, &[Permission::MediaRemove]).await?;
    }
    let drafts = find_drafts_of_article(&mut transaction, request.article, true).await?;
    let article = repository::lock_article(&mut transaction, request.article)
        .await?
        .ok_or(RedactionError::NotFound)?;
    if let Some(stored) = repository::find_existing(&mut transaction, request.id).await? {
        return replay(&mut transaction, request, stored).await;
    }
    let infos = repository::list_revisions(&mut transaction, request.article).await?;
    let selected = selected_revisions(&infos, article.head_revision_id, &request.targets)?;
    let mut to_lock: BTreeSet<Uuid> = selected;
    to_lock.insert(article.head_revision_id);
    to_lock.extend(request.targets.summaries.iter().copied());
    let to_lock: Vec<Uuid> = to_lock.into_iter().collect();
    repository::lock_revisions(&mut transaction, &to_lock).await?;
    let addresses = resolve_addresses(
        &mut transaction,
        request.article,
        &article,
        &request.targets,
        true,
    )
    .await?;
    let media: Vec<MediaId> = request
        .targets
        .media
        .iter()
        .copied()
        .map(MediaId::from)
        .collect();
    if !media.is_empty() {
        lock_media(&mut transaction, &media).await?;
    }

    let plan = compute_plan(
        &mut transaction,
        reads,
        request.article,
        &article,
        &request.targets,
        false,
    )
    .await?;
    if request.dry_run_digest.as_deref() != Some(plan.digest.as_str()) {
        return Err(RedactionError::Changed);
    }
    let retired_uuids: Vec<Uuid> = plan.retired.iter().map(|id| id.as_uuid()).collect();
    let holding = find_drafts_holding(
        &mut transaction,
        &drafts,
        &plan.draft_scan,
        RedactionSubject::Article(request.article),
    )
    .await?;

    let address_identity = repository::find_address_identity(&mut transaction).await?;
    let related_identifiers =
        find_related_identifiers(&mut transaction, "article", request.article, &plan.retired)
            .await?;
    let affected = json!({
        "mapping": mapping_value(&plan.mapping),
        "related_identifiers": related_identifiers,
        "implied_sources": plan.implied_sources.iter().map(ToString::to_string).collect::<Vec<_>>(),
        "addresses": addresses.addresses,
        "address_keys": addresses.keys,
        "address_identity": address_identity,
        "address_change_reasons": addresses.reasons,
        "drafts": holding.len(),
        "media_ids": plan.media,
        "root_style_removed": plan.root_style.is_removed,
        "media": request.targets.media,
    });
    repository::insert_redaction(
        &mut transaction,
        &NewRedaction {
            id: request.id,
            actor: actor.as_uuid(),
            category: request.category,
            case_reference: &request.case_reference,
            article: request.article,
            targets: &request.targets.to_value(),
            affected: &affected,
        },
    )
    .await?;
    for revision in &plan.revisions {
        if let Some(treatment) = revision.treatment {
            repository::insert_treatment(
                &mut transaction,
                request.id,
                revision.id,
                treatment.as_str(),
                revision.head_mapping.as_ref(),
            )
            .await?;
        }
    }
    repository::insert_retired_elements(
        &mut transaction,
        request.id,
        request.article,
        &retired_uuids,
    )
    .await?;

    let mut marker_owners: BTreeSet<Id> = plan.mapping.pairs().map(|(_, fresh)| fresh).collect();
    let mut cleared = ClearedPresentation::default();
    let head_after = rewrite_revisions(
        &mut transaction,
        reads,
        &plan,
        request,
        &infos,
        &mut marker_owners,
        &mut cleared,
    )
    .await?;
    repository::insert_cleared_fields(
        &mut transaction,
        request.id,
        request.article,
        &cleared.outside(&plan.retired),
    )
    .await?;

    if !addresses.addresses.is_empty() {
        repository::redact_addresses(&mut transaction, request.id, &addresses.addresses).await?;
    }
    if !addresses.reasons.is_empty() {
        repository::redact_address_reasons(&mut transaction, &addresses.reasons).await?;
    }

    let head_preview = head_after.as_ref().map(derive_preview);
    if !holding.is_empty() {
        let head = match head_after {
            Some(head) => head,
            None => load_head(&mut transaction, reads, &plan, &infos).await?,
        };
        let context = DraftRewriteContext {
            head: &head,
            retired: &plan.retired,
            mapping: &plan.mapping,
            retires_root_style: plan.root_style.is_removed,
            attached_connectors: &plan.attached_connectors,
            connected_ends: &plan.connected_ends,
            unnamed: &plan.unnamed,
            clears_all_names: false,
        };
        let report = rewrite_drafts_for_redaction(
            &mut transaction,
            Some(reads),
            request.id,
            request.article,
            &holding,
            &context,
        )
        .await?;
        marker_owners.extend(report.markers);
    }
    let markers: Vec<Uuid> = marker_owners.iter().map(|id| id.as_uuid()).collect();
    repository::insert_markers(&mut transaction, request.id, request.article, &markers).await?;

    if plan
        .head_plan()
        .is_some_and(|head| head.treatment == Some(Treatment::Redacted))
    {
        advance_served_content(&mut transaction, request.article, head_preview.as_ref()).await?;
    }
    for id in &media {
        remove_media_in_transaction(
            &mut transaction,
            actor,
            *id,
            request.category.removal_reason(),
            Some(&request.case_reference),
        )
        .await?;
    }
    enqueue_redaction_entry(&mut transaction, request.id).await?;
    record_audit_event(
        &mut transaction,
        AuditEvent {
            actor: Some(actor),
            action: "content.redacted",
            target_type: "redaction",
            target_id: request.id,
            details: json!({
                "subject": { "type": "article", "id": request.article },
                "category": request.category.as_str(),
                "case_reference": request.case_reference,
                "confirm_irreversible": request.confirmed,
                "redacted_revisions": plan.count(Treatment::Redacted),
                "remapped_revisions": plan.count(Treatment::Remapped),
                "unchanged_revisions": plan.count(Treatment::Unchanged),
                "elements": element_count(request),
                "implied_sources": plan.implied_sources.len(),
                "summaries": request.targets.summaries.len(),
                "drafts": holding.len(),
                "addresses": addresses.addresses.len(),
                "address_change_reasons": addresses.reasons.len(),
                "media": media.len(),
            }),
        },
    )
    .await?;
    transaction.commit().await?;

    tracing::info!(
        redaction_id = %request.id,
        article_id = %request.article,
        redacted_revisions = plan.count(Treatment::Redacted),
        remapped_revisions = plan.count(Treatment::Remapped),
        "content redacted"
    );
    let mut connection = db.acquire().await?;
    let written = repository::find_register_status(&mut connection, request.id).await?;
    let open_copies =
        find_open_copies(&mut connection, request.article, &plan.retired_json()).await?;
    Ok(Outcome::Created(Box::new(ExecutionResponse {
        id: request.id,
        affected: CountsResponse {
            redacted_revisions: plan.count(Treatment::Redacted),
            remapped_revisions: plan.count(Treatment::Remapped),
            drafts: holding.len(),
            addresses: addresses.addresses.len(),
            address_change_reasons: addresses.reasons.len(),
        },
        media_ids: plan.media.iter().copied().collect(),
        removed_media_ids: request.targets.media.iter().copied().collect(),
        register: if written { "written" } else { "pending" },
        open_copies,
    })))
}

fn element_count(request: &RedactionRequest) -> usize {
    match &request.targets.elements {
        Some(super::models::ElementSelection::Listed(ids)) => ids.len(),
        _ => 0,
    }
}

pub(super) fn mapping_value(mapping: &IdMapping) -> Value {
    Value::Object(
        mapping
            .pairs()
            .map(|(retired, fresh)| (retired.to_string(), Value::String(fresh.to_string())))
            .collect(),
    )
}

pub(super) async fn load_head(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    plan: &Plan,
    infos: &[repository::RevisionInfo],
) -> Result<Document, RedactionError> {
    let info = infos
        .iter()
        .find(|info| info.id == plan.head)
        .ok_or(RedactionError::NotFound)?;
    let (document, _permit) = read_revision(connection, reads, info).await?;
    Ok(document)
}

async fn rewrite_revisions(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    plan: &Plan,
    request: &RedactionRequest,
    infos: &[repository::RevisionInfo],
    marker_owners: &mut BTreeSet<Id>,
    cleared: &mut ClearedPresentation,
) -> Result<Option<Document>, RedactionError> {
    let mut head_after = None;
    for revision in &plan.revisions {
        let Some(treatment) = revision.treatment else {
            continue;
        };
        if treatment == Treatment::Unchanged && !revision.redacts_summary {
            continue;
        }
        let Some(info) = infos.iter().find(|info| info.id == revision.id) else {
            continue;
        };
        let is_head = revision.id == plan.head;
        let rewritten = match revision.change {
            DocumentChange::None => None,
            DocumentChange::Redact => {
                let (document, _permit) = read_revision(connection, reads, info).await?;
                let targets = if plan.everything {
                    RedactionTargets::Everything
                } else {
                    RedactionTargets::Elements(
                        document
                            .positional_ids()
                            .intersection(&plan.retired)
                            .copied()
                            .collect(),
                    )
                };
                let (mut redacted, cleared_here) =
                    redact_with_cleared(&document, &targets, &plan.mapping)
                        .map_err(map_redact_error)?;
                redacted.clear_names(&plan.unnamed);
                cleared.extend(cleared_here);
                cleared.add_names(&plan.unnamed);
                marker_owners.extend(redacted.marker_owners());
                let encoded = encode(&redacted)?;
                Some((encoded, redacted))
            }
            DocumentChange::Remap => {
                let (document, remapped) = remap_head(
                    connection,
                    reads,
                    info,
                    revision.head_mapping.as_ref(),
                    &plan.retired,
                )
                .await?;
                Some((remapped, document))
            }
        };
        let encoded = rewritten.as_ref().map(|(encoded, _)| encoded.as_str());
        match treatment {
            Treatment::Remapped => {
                if let Some(encoded) = encoded {
                    repository::remap_revision(connection, revision.id, encoded).await?;
                }
            }
            _ => {
                repository::redact_revision(
                    connection,
                    request.id,
                    revision.id,
                    encoded,
                    revision.redacts_summary,
                )
                .await?;
            }
        }
        if is_head {
            head_after = rewritten.map(|(_, document)| document);
        }
    }
    Ok(head_after)
}

fn encode(document: &Document) -> Result<String, RedactionError> {
    serde_json::to_string(document).map_err(|error| RedactionError::Verification(error.to_string()))
}

pub(super) async fn remap_head(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    info: &repository::RevisionInfo,
    head_mapping: Option<&Map<String, Value>>,
    retired: &BTreeSet<Id>,
) -> Result<(Document, String), RedactionError> {
    let pairs = head_mapping
        .ok_or_else(|| RedactionError::Verification("the head has no mapping".to_owned()))?;
    let mapping = IdMapping::from_pairs(pairs.iter().filter_map(|(retired, fresh)| {
        Some((
            retired.parse::<Id>().ok()?,
            fresh.as_str()?.parse::<Id>().ok()?,
        ))
    }))
    .map_err(|error| RedactionError::Verification(error.to_string()))?;
    let _permit = reads
        .reserve(
            u64::try_from(info.document_bytes)
                .unwrap_or(u64::MAX)
                .saturating_mul(REMAP_COPIES),
        )
        .await?;
    let stored = repository::load_document(connection, info.id).await?;
    let remapped = remap_ids(&stored, &mapping);
    verify_remap(&stored, &remapped, &mapping, retired)?;
    let document = Document::from_value(remapped.clone())
        .map_err(|error| RedactionError::Verification(error.code().as_str().to_owned()))?;
    let encoded = serde_json::to_string(&remapped)
        .map_err(|error| RedactionError::Verification(error.to_string()))?;
    Ok((document, encoded))
}

fn verify_remap(
    old: &Value,
    new: &Value,
    mapping: &IdMapping,
    retired: &BTreeSet<Id>,
) -> Result<(), RedactionError> {
    let parse = |value: &Value| {
        Document::from_value(value.clone())
            .map_err(|error| RedactionError::Verification(error.code().as_str().to_owned()))
    };
    let old_document = parse(old)?;
    let new_document = parse(new)?;
    let canonical = |document: &Document| {
        serde_json::to_value(document)
            .map_err(|error| RedactionError::Verification(error.to_string()))
    };
    let expected = remap_ids(&canonical(&old_document)?, mapping);
    if canonical(&new_document)? != expected {
        return Err(RedactionError::Verification(
            "the remapped document differs from the positional remap".to_owned(),
        ));
    }
    if !retired.is_disjoint(&new_document.positional_ids()) {
        return Err(RedactionError::Verification(
            "the remapped document still holds a retired identifier".to_owned(),
        ));
    }
    Ok(())
}
