// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use axum::{extract::rejection::JsonRejection, http::StatusCode};
use escarp_core::document::DocumentError;
use serde_json::json;

use super::{
    CreateArticleError, FindArticleError, PublishRevisionError, PublishingAllowanceError,
    PublishingLimitExceeded, limits::DocumentWritesBusy,
};
use crate::{
    error::{ApiError, ErrorDetails},
    media::MediaId,
};

pub(crate) fn reject_request_body(rejection: &JsonRejection, expected: &str) -> ApiError {
    if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
        return ApiError::PayloadTooLarge;
    }
    ApiError::invalid_request(
        "invalid_request_body",
        format!("request body must be a JSON object with {expected}"),
    )
}

pub(crate) fn reject_document(error: &DocumentError) -> ApiError {
    let code = error.code().as_str();
    match error.location() {
        Some(location) => {
            let mut details = ErrorDetails::new();
            details.insert("location".to_owned(), json!(location.to_string()));
            ApiError::invalid_request_with_details(code, error, details)
        }
        None => ApiError::invalid_request(code, error),
    }
}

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

fn reject_unready_media(error: &impl ToString, media: MediaId) -> ApiError {
    ApiError::conflict_with_details("media_not_ready", error.to_string(), media_details(media))
}

fn reject_unreleased_media(error: &impl ToString, media: MediaId) -> ApiError {
    ApiError::conflict_with_details(
        "media_not_released",
        error.to_string(),
        media_details(media),
    )
}

const DOCUMENT_WRITES_RETRY_AFTER: Duration = Duration::from_secs(1);

impl From<PublishingLimitExceeded> for ApiError {
    fn from(exceeded: PublishingLimitExceeded) -> Self {
        Self::RateLimited {
            retry_after: exceeded.retry_after,
        }
    }
}

impl From<PublishingAllowanceError> for ApiError {
    fn from(error: PublishingAllowanceError) -> Self {
        match error {
            PublishingAllowanceError::LimitExceeded(exceeded) => exceeded.into(),
            PublishingAllowanceError::Database(error) => Self::internal(error),
        }
    }
}

impl From<DocumentWritesBusy> for ApiError {
    fn from(_: DocumentWritesBusy) -> Self {
        Self::ServiceBusy {
            retry_after: DOCUMENT_WRITES_RETRY_AFTER,
        }
    }
}

impl From<FindArticleError> for ApiError {
    fn from(error: FindArticleError) -> Self {
        match error {
            FindArticleError::NotFound => Self::NotFound,
            error => Self::internal(error),
        }
    }
}

impl From<CreateArticleError> for ApiError {
    fn from(error: CreateArticleError) -> Self {
        match error {
            CreateArticleError::SlugTaken => Self::conflict("slug_taken", error),
            CreateArticleError::InvalidTitle(error) => {
                Self::invalid_request("invalid_title", error)
            }
            CreateArticleError::InvalidDocument(error) => reject_document(&error),
            CreateArticleError::LimitExceeded(exceeded) => exceeded.into(),
            CreateArticleError::UnavailableMedia(id) => reject_unavailable_media(&error, id),
            CreateArticleError::MediaNotReady(id) => reject_unready_media(&error, id),
            CreateArticleError::MediaNotReleased(id) => reject_unreleased_media(&error, id),
            CreateArticleError::Database(error) => Self::internal(error),
        }
    }
}

impl From<PublishRevisionError> for ApiError {
    fn from(error: PublishRevisionError) -> Self {
        match error {
            PublishRevisionError::NotFound => Self::NotFound,
            PublishRevisionError::Conflict { head } => {
                let mut details = ErrorDetails::new();
                details.insert(
                    "head_revision_id".to_owned(),
                    json!(head.as_uuid().to_string()),
                );
                Self::conflict_with_details(
                    "revision_conflict",
                    "the article has changed since the base revision",
                    details,
                )
            }
            PublishRevisionError::InvalidTitle(error) => {
                Self::invalid_request("invalid_title", error)
            }
            PublishRevisionError::InvalidDocument(error) => reject_document(&error),
            PublishRevisionError::LimitExceeded(exceeded) => exceeded.into(),
            PublishRevisionError::UnavailableMedia(id) => reject_unavailable_media(&error, id),
            PublishRevisionError::MediaNotReady(id) => reject_unready_media(&error, id),
            PublishRevisionError::MediaNotReleased(id) => reject_unreleased_media(&error, id),
            error => Self::internal(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::response::IntoResponse;
    use escarp_core::document::Document;
    use http_body_util::BodyExt;
    use serde_json::Value;

    use super::*;
    use crate::articles::{ArticleTitleError, RevisionId};

    async fn response_body(error: ApiError) -> (StatusCode, Value) {
        let response = error.into_response();
        let status = response.status();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&body).unwrap())
    }

    fn document_error() -> DocumentError {
        Document::from_value(json!({})).unwrap_err()
    }

    #[tokio::test]
    async fn maps_document_errors_to_their_stable_codes() {
        let (status, body) =
            response_body(CreateArticleError::InvalidDocument(document_error()).into()).await;

        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["error"]["code"], "invalid_schema_version");
        assert!(body["error"].get("details").is_none());
    }

    #[tokio::test]
    async fn maps_creation_errors() {
        for (error, expected_status, expected_code) in [
            (
                CreateArticleError::SlugTaken,
                StatusCode::CONFLICT,
                "slug_taken",
            ),
            (
                CreateArticleError::InvalidTitle(ArticleTitleError::TooLong),
                StatusCode::BAD_REQUEST,
                "invalid_title",
            ),
        ] {
            let (status, body) = response_body(error.into()).await;
            assert_eq!(status, expected_status);
            assert_eq!(body["error"]["code"], expected_code);
        }
    }

    #[tokio::test]
    async fn maps_exhausted_limits_and_busy_writes() {
        let exceeded = PublishingLimitExceeded {
            retry_after: Duration::from_secs(90),
        };
        let response =
            ApiError::from(PublishRevisionError::LimitExceeded(exceeded)).into_response();
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(response.headers()["retry-after"], "90");

        let (status, body) = response_body(DocumentWritesBusy.into()).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body["error"]["code"], "service_busy");
    }

    #[tokio::test]
    async fn reports_the_current_head_of_conflicts() {
        let head = RevisionId::generate();

        let (status, body) = response_body(PublishRevisionError::Conflict { head }.into()).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(body["error"]["code"], "revision_conflict");
        assert_eq!(
            body["error"]["details"],
            json!({ "head_revision_id": head.as_uuid().to_string() })
        );
    }

    #[tokio::test]
    async fn maps_missing_articles_to_not_found() {
        let (status, body) = response_body(PublishRevisionError::NotFound.into()).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["error"]["code"], "not_found");
    }
}
