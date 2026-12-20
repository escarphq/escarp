// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::json;

use super::{MediaId, MediaReferenceError};
use crate::error::{ApiError, ErrorDetails};

fn media_details(media: MediaId) -> ErrorDetails {
    let mut details = ErrorDetails::new();
    details.insert("media_id".to_owned(), json!(media.to_string()));
    details
}

pub(crate) fn reject_unavailable_media(error: &impl ToString, media: MediaId) -> ApiError {
    ApiError::invalid_request_with_details(
        "unavailable_media",
        error.to_string(),
        media_details(media),
    )
}

pub(crate) fn reject_unready_media(error: &impl ToString, media: MediaId) -> ApiError {
    ApiError::conflict_with_details("media_not_ready", error.to_string(), media_details(media))
}

pub(crate) fn reject_unreleased_media(error: &impl ToString, media: MediaId) -> ApiError {
    ApiError::conflict_with_details(
        "media_not_released",
        error.to_string(),
        media_details(media),
    )
}

pub(crate) fn reject_media_reference(error: MediaReferenceError) -> ApiError {
    match error {
        MediaReferenceError::Unavailable(media) => reject_unavailable_media(&error, media),
        MediaReferenceError::NotReady(media) => reject_unready_media(&error, media),
        MediaReferenceError::NotReleased(media) => reject_unreleased_media(&error, media),
        MediaReferenceError::Database(error) => ApiError::internal(error),
    }
}
