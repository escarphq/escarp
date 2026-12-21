// SPDX-License-Identifier: AGPL-3.0-only

use crate::{
    document_reads::DocumentReadsBusy, error::ApiError, media::RemoveMediaError,
    permissions::RoleError,
};

#[derive(Debug, thiserror::Error)]
pub enum RedactionError {
    #[error("you do not have the permissions required for this action")]
    PermissionDenied,
    #[error("{0}")]
    Invalid(String),
    #[error("the request selects more revisions, targets or identifiers than one redaction allows")]
    TooLarge,
    #[error("an execution needs confirm_irreversible and the digest of a dry run")]
    ConfirmationRequired,
    #[error("the article, revision, address or media does not exist")]
    NotFound,
    #[error("no selected revision contains a target")]
    TargetNotFound,
    #[error("the redaction identifier was used for a different request")]
    IdConflict,
    #[error("the effect of the redaction differs from the dry run, run the dry run again")]
    Changed,
    #[error("the head title or the current address must be edited before it can be redacted")]
    RequiresEdit,
    #[error("a selected revision contains content that this server version cannot read")]
    UnsupportedDocument,
    #[error(transparent)]
    Busy(#[from] DocumentReadsBusy),
    #[error("the redaction produced a document that could not be verified")]
    Verification(String),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<RoleError> for RedactionError {
    fn from(error: RoleError) -> Self {
        match error {
            RoleError::Database(error) => Self::Database(error),
            _ => Self::PermissionDenied,
        }
    }
}

impl From<RemoveMediaError> for RedactionError {
    fn from(error: RemoveMediaError) -> Self {
        match error {
            RemoveMediaError::PermissionDenied => Self::PermissionDenied,
            RemoveMediaError::InvalidCaseReference => Self::Invalid(error.to_string()),
            RemoveMediaError::NotFound => Self::NotFound,
            RemoveMediaError::Database(error) => Self::Database(error),
        }
    }
}

impl From<RedactionError> for ApiError {
    fn from(error: RedactionError) -> Self {
        match error {
            RedactionError::PermissionDenied => Self::forbidden("permission_denied", error),
            RedactionError::Invalid(ref message) => {
                Self::invalid_request("invalid_redaction", message)
            }
            RedactionError::TooLarge => Self::invalid_request("redaction_too_large", error),
            RedactionError::ConfirmationRequired => {
                Self::invalid_request("confirmation_required", error)
            }
            RedactionError::NotFound => Self::NotFound,
            RedactionError::TargetNotFound => Self::conflict("redaction_target_not_found", error),
            RedactionError::IdConflict => Self::conflict("redaction_id_conflict", error),
            RedactionError::Changed => Self::conflict("redaction_changed", error),
            RedactionError::RequiresEdit => Self::conflict("redaction_requires_edit", error),
            RedactionError::UnsupportedDocument => Self::conflict("unsupported_document", error),
            RedactionError::Busy(busy) => busy.into(),
            error @ (RedactionError::Verification(_) | RedactionError::Database(_)) => {
                Self::internal(error)
            }
        }
    }
}
