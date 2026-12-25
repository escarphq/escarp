// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use rhemon_core::document::{
    ClearedPresentation, Document, DocumentKind, DraftRewriteContext, Id, IdMapping, RedactionPlan,
    RedactionTargets, ValidationLevel, redact_with_cleared, redaction_fallback_document,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    models::{
        ProfileAffected, ProfileDocumentPreview, ProfileDraftPreview, ProfileDryRunResponse,
        ProfileExecutionResponse, ProfileRedactionRequest, ProfileTargets,
    },
    repository::{self, NewProfileRedaction, StoredDocument},
};
use crate::{
    accounts::IdentityId,
    articles::RedactionSubject,
    audit::{AuditEvent, record_audit_event},
    document_reads::{DocumentReadPermit, DocumentReads},
    drafts::{
        DraftId, DraftScan, find_drafts_holding, find_drafts_of_profile, find_unparseable_drafts,
        rewrite_drafts_for_redaction, root_style_of,
    },
    media::{
        find_profile_document_media, lock_media, referenced_media,
        release_dropped_profile_document_media, unpublish_unused_media,
    },
    permissions::{Permission, authorize_in_transaction},
    redactions::{
        errors::RedactionError,
        models::{ElementSelection, MAX_MAPPING_PAIRS, OpenCopies},
        plan::{
            RootStyleRemoval, element_digests, find_related_identifiers, hex, map_redact_error,
        },
        repository as redaction_repository,
    },
};

pub(in crate::redactions) enum ProfileOutcome {
    DryRun(Box<ProfileDryRunResponse>),
    Created(Box<ProfileExecutionResponse>),
    Replayed(Box<ProfileExecutionResponse>),
}

pub(super) struct LoadedDocument<'a> {
    pub(super) document: Document,
    _permit: DocumentReadPermit<'a>,
}

struct ProfilePlan<'a> {
    stored: Option<StoredDocument>,
    loaded: Option<LoadedDocument<'a>>,
    targets: ProfileTargets,
    retired: BTreeSet<Id>,
    implied_sources: BTreeSet<Id>,
    media: BTreeSet<Uuid>,
    root_style: RootStyleRemoval,
    attached_connectors: BTreeSet<Id>,
    connected_ends: BTreeSet<Id>,
    unnamed: BTreeSet<Id>,
    draft_scan: DraftScan,
    mapping: IdMapping,
    everything: bool,
    element_digests: Vec<crate::redactions::models::ElementDigest>,
    digest: String,
}

pub(super) struct Application<'a> {
    pub(super) identity: IdentityId,
    pub(super) stored_revision: Option<Uuid>,
    pub(super) targets: &'a ProfileTargets,
    pub(super) retired: &'a BTreeSet<Id>,
    pub(super) mapping: &'a IdMapping,
    pub(super) retires_root_style: bool,
    pub(super) attached_connectors: &'a BTreeSet<Id>,
    pub(super) connected_ends: &'a BTreeSet<Id>,
    pub(super) unnamed: &'a BTreeSet<Id>,
    pub(super) clears_all_names: bool,
}

pub(super) struct AppliedProfile {
    pub(super) drafts: usize,
    pub(super) marker_owners: BTreeSet<Id>,
}

pub(in crate::redactions) async fn redact_profile(
    db: &PgPool,
    reads: &DocumentReads,
    actor: IdentityId,
    request: ProfileRedactionRequest,
) -> Result<ProfileOutcome, RedactionError> {
    if request.dry_run {
        return preview(db, reads, &request)
            .await
            .map(Box::new)
            .map(ProfileOutcome::DryRun);
    }
    let mut connection = db.acquire().await?;
    if let Some(stored) = redaction_repository::find_existing(&mut connection, request.id).await? {
        let identity = find_identity(&mut connection, &request).await?;
        return replay(&mut connection, &request, identity, stored).await;
    }
    drop(connection);
    if !request.confirmed || request.dry_run_digest.is_none() {
        return Err(RedactionError::ConfirmationRequired);
    }
    execute(db, reads, actor, &request).await
}

async fn find_identity(
    connection: &mut PgConnection,
    request: &ProfileRedactionRequest,
) -> Result<IdentityId, RedactionError> {
    repository::find_identity_by_username(connection, request.username.as_str())
        .await?
        .ok_or(RedactionError::NotFound)
}

async fn replay(
    connection: &mut PgConnection,
    request: &ProfileRedactionRequest,
    identity: IdentityId,
    stored: redaction_repository::StoredRedaction,
) -> Result<ProfileOutcome, RedactionError> {
    let same_request = stored.subject_type == "profile"
        && stored.subject_id == identity.as_uuid()
        && stored.category == request.category.as_str()
        && stored.case_reference == request.case_reference
        && stored.targets == request.targets.to_value();
    if !same_request {
        return Err(RedactionError::IdConflict);
    }
    let retired = redaction_repository::load_retired_elements(connection, stored.id).await?;
    let retired_json = retired_value(retired.iter().map(ToString::to_string));
    let flag = |key: &str| stored.affected.get(key).and_then(Value::as_bool) == Some(true);
    let response = ProfileExecutionResponse {
        id: request.id,
        affected: ProfileAffected {
            document_redacted: flag("document_redacted"),
            document_withdrawn: flag("document_withdrawn"),
            biography_reset: flag("biography_reset"),
            display_name_reset: flag("display_name_reset"),
            drafts: stored
                .affected
                .get("drafts")
                .and_then(Value::as_u64)
                .and_then(|drafts| usize::try_from(drafts).ok())
                .unwrap_or(0),
        },
        media_ids: stored
            .affected
            .get("media_ids")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|item| item.as_str().and_then(|text| Uuid::try_parse(text).ok()))
            .collect(),
        register: if stored.written { "written" } else { "pending" },
        open_copies: find_open_copies(connection, identity, &retired_json).await?,
    };
    Ok(ProfileOutcome::Replayed(Box::new(response)))
}

pub(super) fn retired_value(ids: impl Iterator<Item = String>) -> Value {
    Value::Object(ids.map(|id| (id, Value::Bool(true))).collect())
}

pub(super) async fn find_open_copies(
    connection: &mut PgConnection,
    identity: IdentityId,
    retired: &Value,
) -> Result<OpenCopies, sqlx::Error> {
    if retired.as_object().is_none_or(serde_json::Map::is_empty) {
        return Ok(OpenCopies {
            articles: Vec::new(),
            profiles: Vec::new(),
        });
    }
    Ok(OpenCopies {
        articles: redaction_repository::find_open_article_copies(connection, Uuid::nil(), retired)
            .await?,
        profiles: repository::find_open_profile_copies(connection, identity, retired).await?,
    })
}

pub(super) async fn load_document<'a>(
    connection: &mut PgConnection,
    reads: &'a DocumentReads,
    identity: IdentityId,
    stored: &StoredDocument,
) -> Result<LoadedDocument<'a>, RedactionError> {
    let permit = reads
        .reserve(u64::try_from(stored.document_bytes).unwrap_or(u64::MAX))
        .await?;
    let value = repository::load_document(connection, identity).await?;
    let document =
        Document::from_value_with(value, DocumentKind::Profile, ValidationLevel::Publication)
            .map(|validated| validated.document)
            .map_err(|error| {
                tracing::warn!(
                    identity_id = %identity.as_uuid(),
                    code = error.code().as_str(),
                    "stored profile document cannot be read for a redaction"
                );
                RedactionError::UnsupportedDocument
            })?;
    Ok(LoadedDocument {
        document,
        _permit: permit,
    })
}

async fn compute_plan<'a>(
    connection: &mut PgConnection,
    reads: &'a DocumentReads,
    identity: IdentityId,
    targets: &ProfileTargets,
    with_digests: bool,
) -> Result<ProfilePlan<'a>, RedactionError> {
    let stored = repository::find_document(connection, identity).await?;
    if (targets.elements.is_some() || targets.withdraw_document) && stored.is_none() {
        return Err(RedactionError::TargetNotFound);
    }
    let mut loaded = None;
    let mut retired = BTreeSet::new();
    let mut implied = BTreeSet::new();
    let mut media = BTreeSet::new();
    let mut digests = Vec::new();
    let mut root_style = RootStyleRemoval::default();
    let mut attached_connectors = BTreeSet::new();
    let mut connected_ends = BTreeSet::new();
    let mut unnamed = BTreeSet::new();
    let mut draft_scan = DraftScan::default();
    let mut everything = false;
    if let (Some(elements), Some(stored)) = (&targets.elements, &stored) {
        let document = load_document(connection, reads, identity, stored).await?;
        let resolved = match elements {
            ElementSelection::Everything => {
                everything = true;
                RedactionTargets::Everything
            }
            ElementSelection::Listed(explicit) => {
                let first = RedactionPlan::new(
                    &document.document,
                    &RedactionTargets::Elements(explicit.clone()),
                )
                .map_err(map_redact_error)?;
                implied = first.implied_sources;
                RedactionTargets::Elements(explicit.union(&implied).copied().collect())
            }
        };
        let plan = RedactionPlan::new(&document.document, &resolved).map_err(map_redact_error)?;
        if !plan.contains_target {
            return Err(RedactionError::TargetNotFound);
        }
        root_style.absorb(&plan);
        draft_scan = DraftScan::new(
            &plan.retired,
            &plan.attached_connectors,
            &plan.connected_ends,
            &plan.unnamed,
            root_style.is_removed.then(|| root_style_of(None)),
        );
        attached_connectors = plan.attached_connectors;
        connected_ends = plan.connected_ends;
        unnamed = plan.unnamed;
        retired = plan.retired;
        media = plan.media.iter().map(|id| id.as_uuid()).collect();
        let is_public = stored.visibility == "public";
        if let (ElementSelection::Listed(explicit), true) = (elements, with_digests && is_public) {
            digests = element_digests(&document.document, explicit);
        }
        loaded = Some(document);
    }
    if retired.len() > MAX_MAPPING_PAIRS {
        return Err(RedactionError::TooLarge);
    }
    let mapping = IdMapping::fresh_for(retired.iter().copied());
    let digest = plan_digest(identity, stored.as_ref(), targets, &retired);
    Ok(ProfilePlan {
        stored,
        loaded,
        targets: targets.clone(),
        retired,
        implied_sources: implied,
        media,
        root_style,
        attached_connectors,
        connected_ends,
        unnamed,
        draft_scan,
        mapping,
        everything,
        element_digests: digests,
        digest,
    })
}

fn plan_digest(
    identity: IdentityId,
    stored: Option<&StoredDocument>,
    targets: &ProfileTargets,
    retired: &BTreeSet<Id>,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(format!("profile:{}\n", identity.as_uuid()));
    if let Some(stored) = stored {
        hasher.update(format!("revision:{}\n", stored.revision_id));
        if targets.withdraw_document {
            hasher.update(format!("visibility:{}\n", stored.visibility));
        }
    }
    hasher.update(format!(
        "targets:{}:{}:{}\n",
        u8::from(targets.biography),
        u8::from(targets.display_name),
        u8::from(targets.withdraw_document)
    ));
    for id in retired {
        hasher.update(format!("retired:{id}\n"));
    }
    hex(&hasher.finalize())
}

async fn preview(
    db: &PgPool,
    reads: &DocumentReads,
    request: &ProfileRedactionRequest,
) -> Result<ProfileDryRunResponse, RedactionError> {
    let mut transaction = db
        .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .await?;
    let identity = find_identity(&mut transaction, request).await?;
    let mut plan = compute_plan(&mut transaction, reads, identity, &request.targets, true).await?;
    let is_document_redacted = plan.loaded.take().is_some();
    let drafts = find_drafts_of_profile(&mut transaction, identity, false).await?;
    let holding = find_drafts_holding(
        &mut transaction,
        &drafts,
        &plan.draft_scan,
        RedactionSubject::Profile(identity.as_uuid()),
    )
    .await?;
    let unparseable = find_unparseable_drafts(&mut transaction, reads, &holding)
        .await?
        .len();
    let open_copies = find_open_copies(&mut transaction, identity, &retired_json(&plan)).await?;
    transaction.commit().await?;
    let is_public = plan
        .stored
        .as_ref()
        .is_none_or(|stored| stored.visibility == "public");
    Ok(ProfileDryRunResponse {
        dry_run_digest: plan.digest.clone(),
        document: plan.stored.as_ref().map(|stored| ProfileDocumentPreview {
            revision_id: stored.revision_id,
            visibility: if stored.visibility == "public" {
                "public"
            } else {
                "private"
            },
            treatment: is_document_redacted.then_some("redacted"),
            elements: plan.element_digests,
        }),
        biography: request.targets.biography,
        display_name: request.targets.display_name,
        withdraw_document: request.targets.withdraw_document,
        drafts: ProfileDraftPreview {
            drafts: holding.len(),
            unparseable_drafts: unparseable,
        },
        media_ids: if is_public {
            plan.media.iter().copied().collect()
        } else {
            Vec::new()
        },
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
        open_copies,
    })
}

fn retired_json(plan: &ProfilePlan<'_>) -> Value {
    retired_value(plan.retired.iter().map(ToString::to_string))
}

async fn execute(
    db: &PgPool,
    reads: &DocumentReads,
    actor: IdentityId,
    request: &ProfileRedactionRequest,
) -> Result<ProfileOutcome, RedactionError> {
    let mut transaction = db.begin().await?;
    authorize_in_transaction(&mut transaction, actor, &[Permission::ContentRedact]).await?;
    let identity = find_identity(&mut transaction, request).await?;
    let drafts = find_drafts_of_profile(&mut transaction, identity, true).await?;
    if !repository::lock_profile(&mut transaction, identity).await? {
        return Err(RedactionError::NotFound);
    }
    if let Some(stored) = redaction_repository::find_existing(&mut transaction, request.id).await? {
        return replay(&mut transaction, request, identity, stored).await;
    }
    let mut plan = compute_plan(&mut transaction, reads, identity, &request.targets, false).await?;
    if request.dry_run_digest.as_deref() != Some(plan.digest.as_str()) {
        return Err(RedactionError::Changed);
    }
    let retired_uuids: Vec<Uuid> = plan.retired.iter().map(|id| id.as_uuid()).collect();
    let holding = find_drafts_holding(
        &mut transaction,
        &drafts,
        &plan.draft_scan,
        RedactionSubject::Profile(identity.as_uuid()),
    )
    .await?;
    let document_redacted = plan.loaded.is_some();
    let related_identifiers = find_related_identifiers(
        &mut transaction,
        "profile",
        identity.as_uuid(),
        &plan.retired,
    )
    .await?;
    let affected = json!({
        "mapping": plan.mapping.pairs()
            .map(|(retired, fresh)| (retired.to_string(), Value::String(fresh.to_string())))
            .collect::<serde_json::Map<_, _>>(),
        "related_identifiers": related_identifiers,
        "implied_sources": plan.implied_sources.iter().map(ToString::to_string).collect::<Vec<_>>(),
        "drafts": holding.len(),
        "media_ids": plan.media,
        "root_style_removed": plan.root_style.is_removed,
        "document_redacted": document_redacted,
        "document_withdrawn": plan.targets.withdraw_document,
        "biography_reset": plan.targets.biography,
        "display_name_reset": plan.targets.display_name,
    });
    repository::insert_redaction(
        &mut transaction,
        &NewProfileRedaction {
            id: request.id,
            actor: actor.as_uuid(),
            category: request.category,
            case_reference: &request.case_reference,
            identity,
            targets: &request.targets.to_value(),
            affected: &affected,
        },
    )
    .await?;
    redaction_repository::insert_retired_elements(
        &mut transaction,
        request.id,
        identity.as_uuid(),
        &retired_uuids,
    )
    .await?;
    let (redacted, cleared) = redact_loaded_document(&plan)?.unzip();
    plan.loaded = None;
    if let Some(cleared) = cleared {
        redaction_repository::insert_cleared_fields(
            &mut transaction,
            request.id,
            identity.as_uuid(),
            &cleared.outside(&plan.retired),
        )
        .await?;
    }
    let application = Application {
        identity,
        stored_revision: plan.stored.as_ref().map(|stored| stored.revision_id),
        targets: &plan.targets,
        retired: &plan.retired,
        mapping: &plan.mapping,
        retires_root_style: plan.root_style.is_removed,
        attached_connectors: &plan.attached_connectors,
        connected_ends: &plan.connected_ends,
        unnamed: &plan.unnamed,
        clears_all_names: false,
    };
    let applied = apply_profile_redaction(
        &mut transaction,
        reads,
        request.id,
        &application,
        redacted,
        &holding,
    )
    .await?;
    let markers: Vec<Uuid> = applied
        .marker_owners
        .iter()
        .map(|id| id.as_uuid())
        .collect();
    redaction_repository::insert_markers(
        &mut transaction,
        request.id,
        identity.as_uuid(),
        &markers,
    )
    .await?;
    crate::redactions::enqueue_redaction_entry(&mut transaction, request.id).await?;
    record_audit_event(
        &mut transaction,
        AuditEvent {
            actor: Some(actor),
            action: "content.redacted",
            target_type: "redaction",
            target_id: request.id,
            details: json!({
                "subject": { "type": "profile", "id": identity.as_uuid() },
                "category": request.category.as_str(),
                "case_reference": request.case_reference,
                "confirm_irreversible": request.confirmed,
                "document_redacted": document_redacted,
                "elements": plan.retired.len(),
                "implied_sources": plan.implied_sources.len(),
                "document_withdrawn": plan.targets.withdraw_document,
                "biography_reset": plan.targets.biography,
                "display_name_reset": plan.targets.display_name,
                "drafts": applied.drafts,
            }),
        },
    )
    .await?;
    transaction.commit().await?;

    tracing::info!(
        redaction_id = %request.id,
        identity_id = %identity.as_uuid(),
        document_redacted,
        "profile content redacted"
    );
    let mut connection = db.acquire().await?;
    let written = redaction_repository::find_register_status(&mut connection, request.id).await?;
    let open_copies = find_open_copies(&mut connection, identity, &retired_json(&plan)).await?;
    Ok(ProfileOutcome::Created(Box::new(
        ProfileExecutionResponse {
            id: request.id,
            affected: ProfileAffected {
                document_redacted,
                document_withdrawn: plan.targets.withdraw_document,
                biography_reset: plan.targets.biography,
                display_name_reset: plan.targets.display_name,
                drafts: applied.drafts,
            },
            media_ids: plan.media.iter().copied().collect(),
            register: if written { "written" } else { "pending" },
            open_copies,
        },
    )))
}

fn redact_loaded_document(
    plan: &ProfilePlan<'_>,
) -> Result<Option<(Document, ClearedPresentation)>, RedactionError> {
    let Some(loaded) = &plan.loaded else {
        return Ok(None);
    };
    let targets = if plan.everything {
        RedactionTargets::Everything
    } else {
        RedactionTargets::Elements(
            loaded
                .document
                .positional_ids()
                .intersection(&plan.retired)
                .copied()
                .collect(),
        )
    };
    redact_with_cleared(&loaded.document, &targets, &plan.mapping)
        .map(Some)
        .map_err(map_redact_error)
}

async fn load_current_or_marker(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    identity: IdentityId,
) -> Result<Document, RedactionError> {
    if let Some(stored) = repository::find_document(connection, identity).await? {
        match load_document(connection, reads, identity, &stored).await {
            Ok(loaded) => return Ok(loaded.document),
            Err(RedactionError::UnsupportedDocument) => {}
            Err(error) => return Err(error),
        }
    }
    redaction_fallback_document(DocumentKind::Profile)
        .map_err(|error| RedactionError::Verification(error.to_string()))
}

pub(super) async fn apply_profile_redaction(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    redaction: Uuid,
    application: &Application<'_>,
    redacted_document: Option<Document>,
    holding: &[DraftId],
) -> Result<AppliedProfile, RedactionError> {
    let identity = application.identity;
    let mut marker_owners = BTreeSet::new();
    if let Some(old_revision) = application.stored_revision {
        let media = find_profile_document_media(connection, identity).await?;
        lock_media(connection, &media).await?;
        let mut encoded = None;
        if let Some(redacted) = &redacted_document {
            marker_owners.extend(application.mapping.pairs().map(|(_, fresh)| fresh));
            marker_owners.extend(redacted.marker_owners());
            encoded = Some(
                serde_json::to_string(redacted)
                    .map_err(|error| RedactionError::Verification(error.to_string()))?,
            );
        }
        let new_revision = Uuid::now_v7();
        repository::rotate_document(
            connection,
            identity,
            new_revision,
            encoded.as_deref(),
            application.targets.withdraw_document,
        )
        .await?;
        if let Some(redacted) = &redacted_document {
            release_dropped_profile_document_media(
                connection,
                identity,
                &referenced_media(redacted),
            )
            .await?;
        }
        if application.targets.withdraw_document {
            let remaining = find_profile_document_media(connection, identity).await?;
            unpublish_unused_media(connection, &remaining).await?;
        }
        repository::move_draft_base(connection, identity, old_revision, new_revision).await?;
    }
    let mut drafts = 0;
    if !holding.is_empty() {
        let head = match redacted_document {
            Some(document) => document,
            None => load_current_or_marker(connection, reads, identity).await?,
        };
        let context = DraftRewriteContext {
            head: &head,
            retired: application.retired,
            mapping: application.mapping,
            retires_root_style: application.retires_root_style,
            attached_connectors: application.attached_connectors,
            connected_ends: application.connected_ends,
            unnamed: application.unnamed,
            clears_all_names: application.clears_all_names,
        };
        let report = rewrite_drafts_for_redaction(
            connection,
            Some(reads),
            redaction,
            identity.as_uuid(),
            holding,
            &context,
        )
        .await
        .map_err(|error| match error {
            crate::drafts::DraftRewriteError::Busy(busy) => RedactionError::Busy(busy),
            crate::drafts::DraftRewriteError::Database(error) => RedactionError::Database(error),
        })?;
        drafts = report.rewritten;
        marker_owners.extend(report.markers);
    }
    repository::reset_profile(
        connection,
        identity,
        application.targets.biography,
        application.targets.display_name,
    )
    .await?;
    Ok(AppliedProfile {
        drafts,
        marker_owners,
    })
}
