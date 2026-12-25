// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use rhemon_core::document::{
    ClearedPresentation, Document, DocumentKind, Id, IdMapping, RedactionPlan, RedactionTargets,
    RetirementIndex, redact_with_cleared, redaction_fallback_document,
};
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use super::{
    models::ProfileTargets,
    repository::{self, StoredDocument},
    service::{
        Application, apply_profile_redaction, find_open_copies, load_document, retired_value,
    },
    verify::{
        BIOGRAPHY, DISPLAY_NAME, DOCUMENT_UNRESOLVED, ELEMENT, WITHDRAWAL,
        find_outstanding_in_profile, is_document_redacted_for,
    },
};
use crate::{
    accounts::IdentityId,
    articles::{RedactionSubject, clearing_any_element, load_stored_mappings},
    audit::{AuditEvent, record_audit_event},
    document_reads::DocumentReads,
    drafts::{
        DraftScan, ReplayDrafts, clear_unreadable_draft_names, find_drafts_of_profile,
        find_drafts_to_replay, root_style_of,
    },
    redactions::{
        errors::RedactionError,
        models::{ElementSelection, OpenCopies},
        plan::{RootStyleRemoval, map_redact_error, recorded_family},
        repository::{self as redaction_repository, NewReplay},
        service::mapping_value,
    },
};

pub(in crate::redactions) struct ProfileReplay<'a> {
    pub(in crate::redactions) replay_id: Uuid,
    pub(in crate::redactions) replay_of: Uuid,
    pub(in crate::redactions) actor: Option<IdentityId>,
    pub(in crate::redactions) identity: IdentityId,
    pub(in crate::redactions) category: &'a str,
    pub(in crate::redactions) case_reference: &'a str,
    pub(in crate::redactions) targets: &'a Value,
    pub(in crate::redactions) recorded: &'a Value,
    pub(in crate::redactions) retired: &'a [Uuid],
    pub(in crate::redactions) markers: &'a [Uuid],
    pub(in crate::redactions) mapping: IdMapping,
    pub(in crate::redactions) identity_adopted: bool,
    pub(in crate::redactions) is_repeated: bool,
}

pub(in crate::redactions) struct ProfileReplayOutcome {
    pub(in crate::redactions) subject_present: bool,
    pub(in crate::redactions) document_redacted: bool,
    pub(in crate::redactions) fallback: bool,
    pub(in crate::redactions) document_untouched: bool,
    pub(in crate::redactions) document_unresolved: bool,
    pub(in crate::redactions) drafts: usize,
    pub(in crate::redactions) open_copies: Option<OpenCopies>,
}

struct Scope {
    family: BTreeSet<Id>,
    retired: BTreeSet<Id>,
    mapping: IdMapping,
    root_style: RootStyleRemoval,
    attached_connectors: BTreeSet<Id>,
    connected_ends: BTreeSet<Id>,
    unnamed: BTreeSet<Id>,
    clears_all_names: bool,
    cleared: ClearedPresentation,
}

#[derive(Default)]
struct RestoredDocument {
    document: Option<Document>,
    fallback: bool,
    unresolved: bool,
}

fn fallback_document() -> Result<RestoredDocument, RedactionError> {
    redaction_fallback_document(DocumentKind::Profile)
        .map(|document| RestoredDocument {
            document: Some(document),
            fallback: true,
            unresolved: false,
        })
        .map_err(|error| RedactionError::Verification(error.to_string()))
}

async fn redact_restored_document(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    replay: &ProfileReplay<'_>,
    stored: &StoredDocument,
    selection: &ElementSelection,
    scope: &mut Scope,
) -> Result<RestoredDocument, RedactionError> {
    let loaded = match load_document(connection, reads, replay.identity, stored).await {
        Ok(loaded) => loaded,
        Err(RedactionError::UnsupportedDocument) => {
            scope.root_style.is_removed |= matches!(selection, ElementSelection::Everything);
            scope.clears_all_names = true;
            return fallback_document();
        }
        Err(error) => return Err(error),
    };
    let targets = match selection {
        ElementSelection::Everything => RedactionTargets::Everything,
        ElementSelection::Listed(_) => {
            let held: BTreeSet<Id> = loaded
                .document
                .positional_ids()
                .intersection(&scope.family)
                .copied()
                .collect();
            if held.is_empty() {
                let is_redacted =
                    is_document_redacted_for(connection, replay.identity, &scope.family).await?;
                scope.clears_all_names |= !is_redacted;
                return Ok(RestoredDocument {
                    unresolved: !is_redacted && !scope.retired.is_empty(),
                    ..RestoredDocument::default()
                });
            }
            RedactionTargets::Elements(held)
        }
    };
    let redacted = RedactionPlan::new(&loaded.document, &targets).and_then(|plan| {
        scope.root_style.absorb(&plan);
        scope.attached_connectors.extend(plan.attached_connectors);
        scope.unnamed.extend(plan.unnamed);
        scope.mapping = scope.mapping.extended_for(plan.retired.iter().copied());
        let mapping = &scope.mapping;
        scope.retired.extend(
            plan.retired
                .into_iter()
                .filter(|id| mapping.get(*id).is_some()),
        );
        redact_with_cleared(&loaded.document, &targets, mapping)
    });
    let index = RetirementIndex::new(&loaded.document);
    scope.connected_ends = index.holders_of(&scope.retired);
    match redacted {
        Ok((document, cleared)) => {
            scope.cleared = cleared;
            Ok(RestoredDocument {
                document: Some(document),
                ..RestoredDocument::default()
            })
        }
        Err(error) => {
            let error = map_redact_error(error);
            tracing::warn!(
                identity_id = %replay.identity.as_uuid(),
                redaction_id = %replay.replay_of,
                %error,
                "profile replay falls back to the marker document"
            );
            let removed = match &targets {
                RedactionTargets::Elements(held) => held.clone(),
                RedactionTargets::Everything => loaded.document.positional_ids(),
            };
            scope.unnamed.extend(index.unnamed_around(&removed));
            fallback_document()
        }
    }
}

fn keep_outstanding_targets(targets: &mut ProfileTargets, outstanding: &BTreeSet<&'static str>) {
    targets.biography &= outstanding.contains(BIOGRAPHY);
    targets.display_name &= outstanding.contains(DISPLAY_NAME);
    targets.withdraw_document &= outstanding.contains(WITHDRAWAL);
    if !outstanding.contains(ELEMENT) && !outstanding.contains(DOCUMENT_UNRESOLVED) {
        targets.elements = None;
    }
}

pub(in crate::redactions) async fn replay_profile(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    replay: ProfileReplay<'_>,
) -> Result<ProfileReplayOutcome, RedactionError> {
    let identity = replay.identity;
    let mut targets = ProfileTargets::from_value(replay.targets.clone())?;
    let mut recorded: BTreeSet<Id> = replay.retired.iter().copied().map(Id::from).collect();
    let drafts = find_drafts_of_profile(connection, identity, true).await?;
    let present = repository::lock_profile(connection, identity).await?;
    if replay.is_repeated {
        let outstanding = find_outstanding_in_profile(
            connection,
            reads,
            replay.replay_of,
            identity,
            replay.targets,
            replay.recorded,
            &recorded,
        )
        .await?;
        keep_outstanding_targets(&mut targets, &outstanding);
        if targets.elements.is_none() {
            recorded.clear();
        }
    }
    let stored_mappings = load_stored_mappings(connection, "profile", identity.as_uuid()).await?;
    let mut scope = Scope {
        family: recorded_family(&recorded, replay.recorded, &stored_mappings),
        mapping: replay.mapping.extended_for(recorded.iter().copied()),
        retired: recorded,
        root_style: RootStyleRemoval::recorded(targets.removes_everything(), replay.recorded),
        attached_connectors: BTreeSet::new(),
        connected_ends: BTreeSet::new(),
        unnamed: BTreeSet::new(),
        clears_all_names: false,
        cleared: ClearedPresentation::default(),
    };
    let changes_document =
        !replay.is_repeated || targets.elements.is_some() || targets.withdraw_document;
    let stored = if present && changes_document {
        repository::find_document(connection, identity).await?
    } else {
        None
    };
    let restored = match (&stored, &targets.elements) {
        (Some(stored), Some(selection)) => {
            redact_restored_document(connection, reads, &replay, stored, selection, &mut scope)
                .await?
        }
        (None, Some(_)) => {
            scope.clears_all_names = true;
            RestoredDocument::default()
        }
        (_, None) => RestoredDocument::default(),
    };
    targets.withdraw_document |= restored.unresolved;
    let document_redacted = restored.document.is_some();
    let retired: Vec<Uuid> = scope.retired.iter().map(|id| id.as_uuid()).collect();
    let holding = if present {
        find_drafts_to_replay(
            connection,
            reads,
            &drafts,
            &DraftScan::new(
                &scope.retired,
                &scope.attached_connectors,
                &scope.connected_ends,
                &scope.unnamed,
                scope.root_style.is_removed.then(|| root_style_of(None)),
            )
            .clearing_all_names(scope.clears_all_names),
            RedactionSubject::Profile(identity.as_uuid()),
        )
        .await?
    } else {
        ReplayDrafts::default()
    };
    let related_identifiers: Vec<String> = scope
        .family
        .difference(&scope.retired)
        .map(ToString::to_string)
        .collect();
    let unresolved_publication = stored
        .as_ref()
        .filter(|_| restored.unresolved)
        .map(|stored| stored.publication.as_str());
    let affected = json!({
        "mapping": mapping_value(&scope.mapping),
        "related_identifiers": related_identifiers,
        "implied_sources": replay.recorded.get("implied_sources").cloned().unwrap_or(json!([])),
        "drafts": holding.count(),
        "media_ids": replay.recorded.get("media_ids").cloned().unwrap_or(json!([])),
        "root_style_removed": scope.root_style.is_removed,
        "document_redacted": document_redacted,
        "document_unresolved": restored.unresolved,
        "unresolved_publication": unresolved_publication,
        "document_withdrawn": targets.withdraw_document && stored.is_some(),
        "biography_reset": targets.biography && present,
        "display_name_reset": targets.display_name && present,
    });
    redaction_repository::insert_replay(
        connection,
        &NewReplay {
            id: replay.replay_id,
            actor: replay.actor.map(|actor| actor.as_uuid()),
            category: replay.category,
            case_reference: replay.case_reference,
            subject_type: "profile",
            subject_id: identity.as_uuid(),
            targets: replay.targets,
            affected: &affected,
            replay_of: replay.replay_of,
        },
    )
    .await?;
    redaction_repository::insert_retired_elements(
        connection,
        replay.replay_id,
        identity.as_uuid(),
        &retired,
    )
    .await?;
    let mut cleared_fields = scope.cleared.outside(&scope.retired);
    if scope.clears_all_names && !scope.retired.is_empty() {
        cleared_fields = clearing_any_element(cleared_fields);
    }
    redaction_repository::insert_cleared_fields(
        connection,
        replay.replay_id,
        identity.as_uuid(),
        &cleared_fields,
    )
    .await?;
    let mut marker_owners: BTreeSet<Uuid> = replay.markers.iter().copied().collect();
    let mut rewritten_drafts = 0;
    if present {
        let application = Application {
            identity,
            stored_revision: stored.as_ref().map(|stored| stored.revision_id),
            targets: &targets,
            retired: &scope.retired,
            mapping: &scope.mapping,
            retires_root_style: scope.root_style.is_removed,
            attached_connectors: &scope.attached_connectors,
            connected_ends: &scope.connected_ends,
            unnamed: &scope.unnamed,
            clears_all_names: scope.clears_all_names,
        };
        let applied = apply_profile_redaction(
            connection,
            reads,
            replay.replay_id,
            &application,
            restored.document,
            &holding.rewritten,
        )
        .await?;
        rewritten_drafts = applied.drafts
            + clear_unreadable_draft_names(connection, replay.replay_id, &holding.names_cleared)
                .await?;
        marker_owners.extend(applied.marker_owners.iter().map(|id| id.as_uuid()));
    }
    let markers: Vec<Uuid> = marker_owners.into_iter().collect();
    redaction_repository::insert_markers(
        connection,
        replay.replay_id,
        identity.as_uuid(),
        &markers,
    )
    .await?;
    let open_copies = if present {
        let retired_json = retired_value(retired.iter().map(ToString::to_string));
        Some(find_open_copies(connection, identity, &retired_json).await?)
    } else {
        None
    };
    record_audit_event(
        connection,
        AuditEvent {
            actor: replay.actor,
            action: "content.redaction_replayed",
            target_type: "redaction",
            target_id: replay.replay_id,
            details: json!({
                "source": "command_line",
                "replay_of": replay.replay_of,
                "subject": { "type": "profile", "id": identity.as_uuid() },
                "subject_missing": !present,
                "category": replay.category,
                "case_reference": replay.case_reference,
                "document_redacted": document_redacted,
                "document_unresolved": restored.unresolved,
                "fallback_documents": u8::from(restored.fallback),
                "document_withdrawn": targets.withdraw_document && stored.is_some(),
                "biography_reset": targets.biography && present,
                "display_name_reset": targets.display_name && present,
                "drafts": rewritten_drafts,
                "identity_adopted": replay.identity_adopted,
            }),
        },
    )
    .await?;
    Ok(ProfileReplayOutcome {
        subject_present: present,
        document_redacted,
        fallback: restored.fallback,
        document_untouched: stored.is_some() && !document_redacted && !restored.unresolved,
        document_unresolved: restored.unresolved,
        drafts: rewritten_drafts,
        open_copies,
    })
}
