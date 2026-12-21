// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{ChangeOutcome, RevertStatus};
use serde_json::{Value, json};

use super::RevertChangesError;
use crate::{
    articles::errors::{
        conflict_with_head, reject_removed_media, reject_unreadable_stored_revision,
        unreadable_stored_document,
    },
    error::{ApiError, ErrorDetails},
    media::{reject_unavailable_media, reject_unready_media, reject_unreleased_media},
};

const MAX_REPORTED_CONFLICTS: usize = 100;

impl From<RevertChangesError> for ApiError {
    fn from(error: RevertChangesError) -> Self {
        match error {
            RevertChangesError::NotFound => Self::NotFound,
            RevertChangesError::Conflict { head } => conflict_with_head(head),
            RevertChangesError::UnknownChange(_) => Self::invalid_request("invalid_changes", error),
            RevertChangesError::ChangesConflict(ref outcomes) => {
                let mut details = ErrorDetails::new();
                details.insert("changes".to_owned(), describe_conflicts(outcomes));
                Self::conflict_with_details("revert_conflict", &error, details)
            }
            RevertChangesError::NothingToRevert => Self::conflict("nothing_to_revert", error),
            RevertChangesError::InvalidTitle(_) => {
                tracing::warn!("reverted title is not accepted by this server version");
                unreadable_stored_document()
            }
            RevertChangesError::Redaction(error) => error.into(),
            RevertChangesError::StoredDocument(ref stored) => {
                reject_unreadable_stored_revision(stored)
            }
            RevertChangesError::LimitExceeded(exceeded) => exceeded.into(),
            RevertChangesError::MediaRemoved(ref media) => reject_removed_media(&error, media),
            RevertChangesError::UnavailableMedia(id) => reject_unavailable_media(&error, id),
            RevertChangesError::MediaNotReady(id) => reject_unready_media(&error, id),
            RevertChangesError::MediaNotReleased(id) => reject_unreleased_media(&error, id),
            RevertChangesError::LicenceConsent(error) => error.into(),
            RevertChangesError::AccountRestricted(restricted) => restricted.into(),
            RevertChangesError::ArticleProtected(protected) => protected.into(),
            RevertChangesError::Busy(busy) => busy.into(),
            RevertChangesError::Database(error) => Self::internal(error),
        }
    }
}

fn describe_conflicts(outcomes: &[ChangeOutcome]) -> Value {
    outcomes
        .iter()
        .filter_map(|outcome| match outcome.status {
            RevertStatus::Conflict(reason) => {
                Some(json!({ "id": outcome.id.to_string(), "reason": reason }))
            }
            RevertStatus::Applicable | RevertStatus::Unchanged => None,
        })
        .take(MAX_REPORTED_CONFLICTS)
        .collect()
}
