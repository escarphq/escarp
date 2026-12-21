// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use rhemon_core::document::Id;
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use super::{models::ProfileTargets, repository, service::load_document};
use crate::{
    accounts::IdentityId,
    articles::load_stored_mappings,
    document_reads::DocumentReads,
    redactions::{errors::RedactionError, models::ElementSelection, plan::recorded_family},
};

pub(super) const BIOGRAPHY: &str = "biography";
pub(super) const DISPLAY_NAME: &str = "display_name";
pub(super) const WITHDRAWAL: &str = "withdrawal";
pub(super) const ELEMENT: &str = "element";
pub(super) const DOCUMENT_UNRESOLVED: &str = "document_unresolved";

#[derive(sqlx::FromRow)]
struct ProfileState {
    holds_removed_biography: bool,
    holds_removed_display_name: bool,
    is_shown_despite_withdrawal: bool,
    is_public: bool,
    is_published_since: bool,
}

pub(super) async fn is_document_redacted_for(
    connection: &mut PgConnection,
    identity: IdentityId,
    family: &BTreeSet<Id>,
) -> Result<bool, sqlx::Error> {
    let family: Vec<Uuid> = family.iter().map(|id| id.as_uuid()).collect();
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1
             FROM redactions
             JOIN redacted_elements ON redacted_elements.redaction_id = redactions.id
             WHERE redactions.subject_type = 'profile'
               AND redactions.subject_id = $1
               AND redacted_elements.element_id = ANY($2)
               AND redactions.affected @> '{\"document_redacted\": true}')",
    )
    .bind(identity)
    .bind(family)
    .fetch_one(connection)
    .await
}

async fn find_state(
    connection: &mut PgConnection,
    entry: Uuid,
    identity: IdentityId,
) -> Result<Option<ProfileState>, sqlx::Error> {
    sqlx::query_as(
        "SELECT profiles.biography <> ''
                    AND NOT COALESCE(profiles.updated_at > applied.biography_at, false)
                    AS holds_removed_biography,
                profiles.display_name <> identities.username
                    AND NOT COALESCE(profiles.updated_at > applied.display_name_at, false)
                    AS holds_removed_display_name,
                COALESCE(
                    documents.visibility = 'public'
                        AND NOT COALESCE(documents.shown_at > applied.withdrawn_at, false),
                    false) AS is_shown_despite_withdrawal,
                COALESCE(documents.visibility = 'public', false) AS is_public,
                COALESCE(documents.published_at > applied.document_at, false)
                    AS is_published_since
         FROM profiles
         JOIN identities ON identities.id = profiles.identity_id
         LEFT JOIN LATERAL (
             SELECT visibility, published_at,
                    GREATEST(published_at, visibility_changed_at) AS shown_at
             FROM profile_documents WHERE identity_id = profiles.identity_id
         ) AS documents ON true
         CROSS JOIN (
             SELECT COALESCE(
                        max(created_at) FILTER (
                            WHERE affected @> '{\"biography_reset\": true}'),
                        min(created_at)) AS biography_at,
                    COALESCE(
                        max(created_at) FILTER (
                            WHERE affected @> '{\"display_name_reset\": true}'),
                        min(created_at)) AS display_name_at,
                    COALESCE(
                        max(created_at) FILTER (
                            WHERE affected @> '{\"document_withdrawn\": true}'),
                        min(created_at)) AS withdrawn_at,
                    COALESCE(
                        max(created_at) FILTER (
                            WHERE affected @> '{\"document_redacted\": true}'
                               OR affected @> '{\"document_unresolved\": true}'),
                        min(created_at)) AS document_at
             FROM redactions WHERE id = $2 OR replay_of = $2
         ) AS applied
         WHERE profiles.identity_id = $1",
    )
    .bind(identity)
    .bind(entry)
    .fetch_optional(connection)
    .await
}

pub(in crate::redactions) async fn find_outstanding_in_profile(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    entry: Uuid,
    identity: IdentityId,
    targets: &Value,
    recorded: &Value,
    retired: &BTreeSet<Id>,
) -> Result<BTreeSet<&'static str>, RedactionError> {
    let targets = ProfileTargets::from_value(targets.clone())?;
    let mut codes = BTreeSet::new();
    let Some(state) = find_state(connection, entry, identity).await? else {
        return Ok(codes);
    };
    if targets.biography && state.holds_removed_biography {
        codes.insert(BIOGRAPHY);
    }
    if targets.display_name && state.holds_removed_display_name {
        codes.insert(DISPLAY_NAME);
    }
    if targets.withdraw_document && state.is_shown_despite_withdrawal {
        codes.insert(WITHDRAWAL);
    }
    if retired.is_empty() {
        return Ok(codes);
    }
    let Some(stored) = repository::find_document(connection, identity).await? else {
        return Ok(codes);
    };
    let mappings = load_stored_mappings(connection, "profile", identity.as_uuid()).await?;
    let family = recorded_family(retired, recorded, &mappings);
    let forbidden = if state.is_published_since {
        retired
    } else {
        &family
    };
    let document = match load_document(connection, reads, identity, &stored).await {
        Ok(loaded) => loaded.document,
        Err(RedactionError::UnsupportedDocument) => {
            if !state.is_published_since {
                codes.insert(ELEMENT);
            }
            return Ok(codes);
        }
        Err(error) => return Err(error),
    };
    let held = document.positional_ids();
    let removed = document.removed_ids();
    let is_partly_removed =
        targets.removes_everything() && !state.is_published_since && !document.is_fully_removed();
    if is_partly_removed || held.intersection(forbidden).any(|id| !removed.contains(id)) {
        codes.insert(ELEMENT);
    }
    if matches!(targets.elements, Some(ElementSelection::Listed(_)))
        && state.is_public
        && !state.is_published_since
        && held.is_disjoint(&family)
        && !is_document_redacted_for(connection, identity, &family).await?
    {
        codes.insert(DOCUMENT_UNRESOLVED);
    }
    Ok(codes)
}
