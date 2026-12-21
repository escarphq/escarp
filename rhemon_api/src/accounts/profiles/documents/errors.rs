// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::json;

use super::{
    ChangeProfileDocumentError, FindProfileDocumentError, ProfileRevisionId,
    PublishProfileDocumentError,
};
use crate::{
    articles::reject_document,
    error::{ApiError, ErrorDetails},
    media::reject_media_reference,
};

fn reject_stale_revision(error: &impl ToString, head: ProfileRevisionId) -> ApiError {
    let mut details = ErrorDetails::new();
    details.insert(
        "head_revision_id".to_owned(),
        json!(head.as_uuid().to_string()),
    );
    ApiError::conflict_with_details("revision_conflict", error.to_string(), details)
}

impl From<FindProfileDocumentError> for ApiError {
    fn from(error: FindProfileDocumentError) -> Self {
        match error {
            FindProfileDocumentError::Busy(busy) => busy.into(),
            error => Self::internal(error),
        }
    }
}

impl From<PublishProfileDocumentError> for ApiError {
    fn from(error: PublishProfileDocumentError) -> Self {
        match error {
            PublishProfileDocumentError::MissingProfile => Self::NotFound,
            PublishProfileDocumentError::Conflict { head } => reject_stale_revision(&error, head),
            PublishProfileDocumentError::InvalidDocument(error) => reject_document(&error),
            PublishProfileDocumentError::Redaction(error) => error.into(),
            PublishProfileDocumentError::Media(error) => reject_media_reference(error),
            PublishProfileDocumentError::AccountRestricted(restricted) => restricted.into(),
            PublishProfileDocumentError::LicenceConsent(error) => error.into(),
            error => Self::internal(error),
        }
    }
}

impl From<ChangeProfileDocumentError> for ApiError {
    fn from(error: ChangeProfileDocumentError) -> Self {
        match error {
            ChangeProfileDocumentError::NotFound => Self::NotFound,
            ChangeProfileDocumentError::Conflict { head } => reject_stale_revision(&error, head),
            ChangeProfileDocumentError::Redaction(error) => error.into(),
            ChangeProfileDocumentError::Media(error) => reject_media_reference(error),
            ChangeProfileDocumentError::AccountRestricted(restricted) => restricted.into(),
            ChangeProfileDocumentError::Database(error) => Self::internal(error),
        }
    }
}
