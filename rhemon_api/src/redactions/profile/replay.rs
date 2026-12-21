// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use rhemon_core::document::{
    Document, DocumentKind, Id, IdMapping, RedactionTargets, redact, redaction_fallback_document,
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
};
use crate::{
    accounts::IdentityId,
    audit::{AuditEvent, record_audit_event},
    document_reads::DocumentReads,
    drafts::{find_drafts_holding, find_drafts_of_profile},
    redactions::{
        errors::RedactionError,
        models::{ElementSelection, OpenCopies},
        plan::map_redact_error,
        repository::{self as redaction_repository, NewReplay},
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
}

pub(in crate::redactions) struct ProfileReplayOutcome {
    pub(in crate::redactions) subject_present: bool,
    pub(in crate::redactions) document_redacted: bool,
    pub(in crate::redactions) fallback: bool,
    pub(in crate::redactions) document_untouched: bool,
    pub(in crate::redactions) open_copies: Option<OpenCopies>,
}

struct RestoredDocument {
    document: Option<Document>,
    fallback: bool,
}

fn fallback_document() -> Result<RestoredDocument, RedactionError> {
    redaction_fallback_document(DocumentKind::Profile)
        .map(|document| RestoredDocument {
            document: Some(document),
            fallback: true,
        })
        .map_err(|error| RedactionError::Verification(error.to_string()))
}

async fn redact_restored_document(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    replay: &ProfileReplay<'_>,
    stored: &StoredDocument,
    selection: &ElementSelection,
    retired: &BTreeSet<Id>,
) -> Result<RestoredDocument, RedactionError> {
    let loaded = match load_document(connection, reads, replay.identity, stored).await {
        Ok(loaded) => loaded,
        Err(RedactionError::UnsupportedDocument) => return fallback_document(),
        Err(error) => return Err(error),
    };
    let targets = match selection {
        ElementSelection::Everything => RedactionTargets::Everything,
        ElementSelection::Listed(_) => {
            let held: BTreeSet<Id> = loaded
                .document
                .positional_ids()
                .intersection(retired)
                .copied()
                .collect();
            if held.is_empty() {
                return Ok(RestoredDocument {
                    document: None,
                    fallback: false,
                });
            }
            RedactionTargets::Elements(held)
        }
    };
    match redact(&loaded.document, &targets, &replay.mapping) {
        Ok(document) => Ok(RestoredDocument {
            document: Some(document),
            fallback: false,
        }),
        Err(error) => {
            let error = map_redact_error(error);
            tracing::warn!(
                identity_id = %replay.identity.as_uuid(),
                redaction_id = %replay.replay_of,
                %error,
                "profile replay falls back to the marker document"
            );
            fallback_document()
        }
    }
}

pub(in crate::redactions) async fn replay_profile(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    replay: ProfileReplay<'_>,
) -> Result<ProfileReplayOutcome, RedactionError> {
    let identity = replay.identity;
    let targets = ProfileTargets::from_value(replay.targets.clone())?;
    let retired: BTreeSet<Id> = replay.retired.iter().copied().map(Id::from).collect();
    let drafts = find_drafts_of_profile(connection, identity, true).await?;
    let present = repository::lock_profile(connection, identity).await?;
    let stored = if present {
        repository::find_document(connection, identity).await?
    } else {
        None
    };
    let holding = if present {
        find_drafts_holding(connection, &drafts, replay.retired).await?
    } else {
        Vec::new()
    };
    let restored = match (&stored, &targets.elements) {
        (Some(stored), Some(selection)) => {
            redact_restored_document(connection, reads, &replay, stored, selection, &retired)
                .await?
        }
        _ => RestoredDocument {
            document: None,
            fallback: false,
        },
    };
    let document_redacted = restored.document.is_some();
    let affected = json!({
        "mapping": replay.recorded.get("mapping").cloned().unwrap_or(Value::Null),
        "implied_sources": replay.recorded.get("implied_sources").cloned().unwrap_or(json!([])),
        "drafts": holding.len(),
        "media_ids": replay.recorded.get("media_ids").cloned().unwrap_or(json!([])),
        "document_redacted": document_redacted,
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
        replay.retired,
    )
    .await?;
    let mut marker_owners: BTreeSet<Uuid> = replay.markers.iter().copied().collect();
    if present {
        let application = Application {
            identity,
            stored_revision: stored.as_ref().map(|stored| stored.revision_id),
            targets: &targets,
            retired: &retired,
            mapping: &replay.mapping,
        };
        let applied = apply_profile_redaction(
            connection,
            reads,
            replay.replay_id,
            &application,
            restored.document,
            &holding,
        )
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
        let retired_json = retired_value(replay.retired.iter().map(ToString::to_string));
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
                "fallback_documents": u8::from(restored.fallback),
                "document_withdrawn": targets.withdraw_document && stored.is_some(),
                "biography_reset": targets.biography && present,
                "display_name_reset": targets.display_name && present,
                "drafts": holding.len(),
                "identity_adopted": replay.identity_adopted,
            }),
        },
    )
    .await?;
    Ok(ProfileReplayOutcome {
        subject_present: present,
        document_redacted,
        fallback: restored.fallback,
        document_untouched: stored.is_some() && !document_redacted,
        open_copies,
    })
}
