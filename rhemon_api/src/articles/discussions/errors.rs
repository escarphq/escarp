// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::json;

use super::{
    body::CommentBodyError,
    service::{CreateCommentError, EditCommentError, EraseCommentError, ModerateCommentError},
};
use crate::error::{ApiError, ErrorDetails};

pub(super) fn reject_comment_field(field: &'static str, message: impl ToString) -> ApiError {
    let mut details = ErrorDetails::new();
    details.insert("field".to_owned(), json!(field));
    ApiError::invalid_request_with_details("invalid_comment", message, details)
}

impl From<CommentBodyError> for ApiError {
    fn from(error: CommentBodyError) -> Self {
        reject_comment_field("body", error)
    }
}

impl From<CreateCommentError> for ApiError {
    fn from(error: CreateCommentError) -> Self {
        match error {
            CreateCommentError::ArticleNotFound => Self::NotFound,
            CreateCommentError::InvalidParent => Self::invalid_request("invalid_parent", error),
            CreateCommentError::ParentDeleted => Self::conflict("parent_deleted", error),
            CreateCommentError::IdTaken => Self::conflict("comment_conflict", error),
            CreateCommentError::LimitExceeded(exceeded) => Self::LimitReached {
                code: "comment_limit_exceeded",
                message: exceeded.to_string(),
                retry_after: exceeded.retry_after,
            },
            CreateCommentError::AccountRestricted(restricted) => restricted.into(),
            CreateCommentError::Database(error) => Self::internal(error),
        }
    }
}

impl From<EditCommentError> for ApiError {
    fn from(error: EditCommentError) -> Self {
        match error {
            EditCommentError::NotFound => Self::NotFound,
            EditCommentError::Deleted => Self::conflict("comment_deleted", error),
            EditCommentError::StaleVersion { current } => {
                let mut details = ErrorDetails::new();
                details.insert("current_version".to_owned(), json!(current));
                Self::conflict_with_details("comment_conflict", error, details)
            }
            EditCommentError::AccountRestricted(restricted) => restricted.into(),
            EditCommentError::Database(error) => Self::internal(error),
        }
    }
}

impl From<EraseCommentError> for ApiError {
    fn from(error: EraseCommentError) -> Self {
        match error {
            EraseCommentError::NotFound => Self::NotFound,
            EraseCommentError::Database(error) => Self::internal(error),
        }
    }
}

impl From<ModerateCommentError> for ApiError {
    fn from(error: ModerateCommentError) -> Self {
        match error {
            ModerateCommentError::NotFound => Self::NotFound,
            ModerateCommentError::Erased => Self::conflict("comment_erased", error),
            ModerateCommentError::Role(error) => error.into(),
            ModerateCommentError::Database(error) => Self::internal(error),
        }
    }
}
