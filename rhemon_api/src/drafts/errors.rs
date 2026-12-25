// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use rhemon_core::document::ErrorCode;
use serde_json::json;

use super::{
    CreateDraftError, DeleteDraftError, DraftId, DraftUsage, DraftVersion, FindDraftError,
    PublishDraftError, PublishedDraft, SaveDraftError, limits::DraftDocumentsBusy,
};
use crate::{
    articles::{reject_document, reject_undetermined_article},
    error::{ApiError, ErrorDetails},
    media::reject_unavailable_media,
};

const DRAFT_DOCUMENTS_RETRY_AFTER: Duration = Duration::from_secs(1);

impl From<DraftDocumentsBusy> for ApiError {
    fn from(_: DraftDocumentsBusy) -> Self {
        Self::ServiceBusy {
            retry_after: DRAFT_DOCUMENTS_RETRY_AFTER,
        }
    }
}

fn reject_existing_draft(error: &impl ToString, draft: DraftId) -> ApiError {
    let mut details = ErrorDetails::new();
    details.insert("draft_id".to_owned(), json!(draft.as_uuid().to_string()));
    ApiError::conflict_with_details("draft_exists", error.to_string(), details)
}

fn reject_exhausted_quota(error: &impl ToString, usage: DraftUsage) -> ApiError {
    let mut details = ErrorDetails::new();
    details.insert("drafts".to_owned(), json!(usage.drafts));
    details.insert("stored_bytes".to_owned(), json!(usage.stored_bytes));
    details.insert("draft_limit".to_owned(), json!(usage.draft_limit));
    details.insert("quota_bytes".to_owned(), json!(usage.quota_bytes));
    ApiError::conflict_with_details("draft_quota_exceeded", error.to_string(), details)
}

fn reject_stale_version(error: &impl ToString, current: DraftVersion) -> ApiError {
    let mut details = ErrorDetails::new();
    details.insert("current_version".to_owned(), json!(current.get()));
    ApiError::conflict_with_details("draft_conflict", error.to_string(), details)
}

fn reject_redacted_version(error: &impl ToString, current: DraftVersion) -> ApiError {
    let mut details = ErrorDetails::new();
    details.insert("current_version".to_owned(), json!(current.get()));
    details.insert("reason".to_owned(), json!("redaction"));
    ApiError::conflict_with_details("draft_conflict", error.to_string(), details)
}

fn reject_published_draft(error: &impl ToString, published: PublishedDraft) -> ApiError {
    let mut details = ErrorDetails::new();
    let revision = match published {
        PublishedDraft::Article {
            article_id,
            revision_id,
        } => {
            details.insert(
                "article_id".to_owned(),
                json!(article_id.as_uuid().to_string()),
            );
            revision_id.as_uuid()
        }
        PublishedDraft::Profile { revision_id } => revision_id.as_uuid(),
    };
    details.insert("revision_id".to_owned(), json!(revision.to_string()));
    ApiError::conflict_with_details("draft_published", error.to_string(), details)
}

fn reject_unreadable_draft(draft: DraftId, code: ErrorCode) -> ApiError {
    tracing::warn!(
        draft_id = %draft.as_uuid(),
        code = code.as_str(),
        "stored draft cannot be read by this server version"
    );
    if code == ErrorCode::UnsupportedSchemaVersion {
        return ApiError::conflict(
            "unsupported_schema_version",
            "the draft was saved with a newer document schema",
        );
    }
    ApiError::conflict(
        "unsupported_document",
        "the draft contains content that this server version cannot read",
    )
}

fn reject_unknown_base_revision(error: &impl ToString) -> ApiError {
    ApiError::invalid_request("invalid_base_revision", error.to_string())
}

impl From<CreateDraftError> for ApiError {
    fn from(error: CreateDraftError) -> Self {
        match error {
            CreateDraftError::InvalidDocument(error) => reject_document(&error),
            CreateDraftError::DraftExists(draft) => reject_existing_draft(&error, draft),
            CreateDraftError::UnknownBaseRevision => reject_unknown_base_revision(&error),
            CreateDraftError::UnknownTranslationSource => {
                Self::invalid_request("invalid_translation_source", error)
            }
            CreateDraftError::UndeterminedTranslationSource { article } => {
                reject_undetermined_article(&error, article)
            }
            CreateDraftError::QuotaExceeded(usage) => reject_exhausted_quota(&error, usage),
            CreateDraftError::UnavailableMedia(media) => reject_unavailable_media(&error, media),
            CreateDraftError::Redaction(error) => error.into(),
            CreateDraftError::Database(error) => Self::internal(error),
        }
    }
}

impl From<SaveDraftError> for ApiError {
    fn from(error: SaveDraftError) -> Self {
        match error {
            SaveDraftError::NotFound => Self::NotFound,
            SaveDraftError::Published(published) => reject_published_draft(&error, published),
            SaveDraftError::Conflict { current } => reject_stale_version(&error, current),
            SaveDraftError::RedactionConflict { current } => {
                reject_redacted_version(&error, current)
            }
            SaveDraftError::InvalidDocument(error) => reject_document(&error),
            SaveDraftError::Redaction(error) => error.into(),
            SaveDraftError::Busy(busy) => busy.into(),
            SaveDraftError::UnknownBaseRevision => reject_unknown_base_revision(&error),
            SaveDraftError::BaseRevisionNotApplicable
            | SaveDraftError::SlugNotApplicable
            | SaveDraftError::LanguageNotApplicable
            | SaveDraftError::TextKindNotApplicable => {
                Self::invalid_request("invalid_draft_target", error)
            }
            SaveDraftError::QuotaExceeded(usage) => reject_exhausted_quota(&error, usage),
            SaveDraftError::UnavailableMedia(media) => reject_unavailable_media(&error, media),
            SaveDraftError::Database(error) => Self::internal(error),
        }
    }
}

impl From<DeleteDraftError> for ApiError {
    fn from(error: DeleteDraftError) -> Self {
        match error {
            DeleteDraftError::NotFound => Self::NotFound,
            DeleteDraftError::Published(published) => reject_published_draft(&error, published),
            DeleteDraftError::Conflict { current } => reject_stale_version(&error, current),
            DeleteDraftError::Database(error) => Self::internal(error),
        }
    }
}

impl From<FindDraftError> for ApiError {
    fn from(error: FindDraftError) -> Self {
        match error {
            FindDraftError::NotFound => Self::NotFound,
            FindDraftError::Published(published) => reject_published_draft(&error, published),
            FindDraftError::StoredDocument { draft, code } => reject_unreadable_draft(draft, code),
            FindDraftError::Busy(busy) => busy.into(),
            FindDraftError::Database(error) => Self::internal(error),
        }
    }
}

impl From<PublishDraftError> for ApiError {
    fn from(error: PublishDraftError) -> Self {
        match error {
            PublishDraftError::NotFound => Self::NotFound,
            PublishDraftError::AlreadyPublished(published) => {
                reject_published_draft(&error, published)
            }
            PublishDraftError::Conflict { current } => reject_stale_version(&error, current),
            PublishDraftError::RedactionConflict { current } => {
                reject_redacted_version(&error, current)
            }
            PublishDraftError::Busy(busy) => busy.into(),
            PublishDraftError::StoredDocument { draft, code } => {
                reject_unreadable_draft(draft, code)
            }
            PublishDraftError::InvalidDocument(error) => reject_document(&error),
            PublishDraftError::SlugRequired => Self::invalid_request("slug_required", error),
            PublishDraftError::InvalidSlug(error) => Self::invalid_request("invalid_slug", error),
            PublishDraftError::Create(error) => error.into(),
            PublishDraftError::Publish(error) => error.into(),
            PublishDraftError::PublishProfile(error) => error.into(),
            PublishDraftError::FindProfile(error) => error.into(),
            PublishDraftError::Database(error) => Self::internal(error),
        }
    }
}
