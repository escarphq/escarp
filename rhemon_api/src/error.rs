// SPDX-License-Identifier: AGPL-3.0-only

use std::{error::Error, time::Duration};

use axum::{
    Json,
    http::{
        HeaderValue, StatusCode,
        header::{RETRY_AFTER, WWW_AUTHENTICATE},
    },
    response::{IntoResponse, Response},
};
use serde::Serialize;
use serde_json::{Map, Value};

const INVALID_BEARER_TOKEN_CHALLENGE: HeaderValue =
    HeaderValue::from_static("Bearer error=\"invalid_token\"");

pub type ErrorDetails = Map<String, Value>;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("the requested resource does not exist")]
    NotFound,
    #[error("the database is unavailable")]
    DatabaseUnavailable(#[source] sqlx::Error),
    #[error("{message}")]
    InvalidRequest {
        code: &'static str,
        message: String,
        details: Option<ErrorDetails>,
    },
    #[error("{message}")]
    Unauthenticated { code: &'static str, message: String },
    #[error("the token is invalid, revoked or expired")]
    InvalidBearerToken,
    #[error("{message}")]
    Forbidden {
        code: &'static str,
        message: String,
        details: Option<ErrorDetails>,
    },
    #[error("{message}")]
    Conflict {
        code: &'static str,
        message: String,
        details: Option<ErrorDetails>,
    },
    #[error("{message}")]
    Gone { code: &'static str, message: String },
    #[error("the request body is too large")]
    PayloadTooLarge,
    #[error("{message}")]
    UnsupportedMediaType { code: &'static str, message: String },
    #[error("the request took too long")]
    RequestTimeout,
    #[error("too many requests, try again later")]
    RateLimited { retry_after: Duration },
    #[error("{message}")]
    LimitReached {
        code: &'static str,
        message: String,
        retry_after: Duration,
    },
    #[error("the service is busy, try again later")]
    ServiceBusy { retry_after: Duration },
    #[error("{message}")]
    ServiceUnavailable {
        code: &'static str,
        message: String,
        retry_after: Option<Duration>,
    },
    #[error("an internal error occurred")]
    Internal(#[source] Box<dyn Error + Send + Sync>),
}

impl ApiError {
    pub fn invalid_request(code: &'static str, message: impl ToString) -> Self {
        Self::InvalidRequest {
            code,
            message: message.to_string(),
            details: None,
        }
    }

    pub fn invalid_request_with_details(
        code: &'static str,
        message: impl ToString,
        details: ErrorDetails,
    ) -> Self {
        Self::InvalidRequest {
            code,
            message: message.to_string(),
            details: Some(details),
        }
    }

    pub fn unauthenticated(code: &'static str, message: impl ToString) -> Self {
        Self::Unauthenticated {
            code,
            message: message.to_string(),
        }
    }

    pub fn forbidden(code: &'static str, message: impl ToString) -> Self {
        Self::Forbidden {
            code,
            message: message.to_string(),
            details: None,
        }
    }

    pub fn forbidden_with_details(
        code: &'static str,
        message: impl ToString,
        details: ErrorDetails,
    ) -> Self {
        Self::Forbidden {
            code,
            message: message.to_string(),
            details: Some(details),
        }
    }

    pub fn conflict(code: &'static str, message: impl ToString) -> Self {
        Self::Conflict {
            code,
            message: message.to_string(),
            details: None,
        }
    }

    pub fn conflict_with_details(
        code: &'static str,
        message: impl ToString,
        details: ErrorDetails,
    ) -> Self {
        Self::Conflict {
            code,
            message: message.to_string(),
            details: Some(details),
        }
    }

    pub fn gone(code: &'static str, message: impl ToString) -> Self {
        Self::Gone {
            code,
            message: message.to_string(),
        }
    }

    pub fn unsupported_media_type(code: &'static str, message: impl ToString) -> Self {
        Self::UnsupportedMediaType {
            code,
            message: message.to_string(),
        }
    }

    pub fn internal(source: impl Error + Send + Sync + 'static) -> Self {
        Self::Internal(Box::new(source))
    }

    fn status(&self) -> StatusCode {
        match self {
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::DatabaseUnavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
            Self::InvalidRequest { .. } => StatusCode::BAD_REQUEST,
            Self::Unauthenticated { .. } | Self::InvalidBearerToken => StatusCode::UNAUTHORIZED,
            Self::Forbidden { .. } => StatusCode::FORBIDDEN,
            Self::Conflict { .. } => StatusCode::CONFLICT,
            Self::Gone { .. } => StatusCode::GONE,
            Self::PayloadTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            Self::UnsupportedMediaType { .. } => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Self::RequestTimeout => StatusCode::REQUEST_TIMEOUT,
            Self::RateLimited { .. } | Self::LimitReached { .. } => StatusCode::TOO_MANY_REQUESTS,
            Self::ServiceBusy { .. } | Self::ServiceUnavailable { .. } => {
                StatusCode::SERVICE_UNAVAILABLE
            }
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    fn code(&self) -> &'static str {
        match self {
            Self::NotFound => "not_found",
            Self::DatabaseUnavailable(_) => "database_unavailable",
            Self::InvalidRequest { code, .. }
            | Self::Unauthenticated { code, .. }
            | Self::Forbidden { code, .. }
            | Self::Conflict { code, .. }
            | Self::Gone { code, .. }
            | Self::UnsupportedMediaType { code, .. }
            | Self::LimitReached { code, .. }
            | Self::ServiceUnavailable { code, .. } => code,
            Self::PayloadTooLarge => "request_body_too_large",
            Self::RequestTimeout => "request_timeout",
            Self::RateLimited { .. } => "rate_limited",
            Self::InvalidBearerToken => "invalid_token",
            Self::ServiceBusy { .. } => "service_busy",
            Self::Internal(_) => "internal_error",
        }
    }
}

#[derive(Serialize)]
struct ErrorResponse {
    error: ErrorBody,
}

#[derive(Serialize)]
struct ErrorBody {
    code: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<ErrorDetails>,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status();
        if let Self::ServiceBusy { .. } = self {
            tracing::warn!("request rejected because the service is busy");
        } else if let Self::ServiceUnavailable { code, .. } = self {
            tracing::warn!(code, "request rejected because a service is unavailable");
        } else if status.is_server_error() {
            tracing::error!(error = ?self, "request failed");
        }

        let retry_after = match &self {
            Self::RateLimited { retry_after }
            | Self::LimitReached { retry_after, .. }
            | Self::ServiceBusy { retry_after } => Some(retry_after_seconds(*retry_after)),
            Self::ServiceUnavailable { retry_after, .. } => retry_after.map(retry_after_seconds),
            _ => None,
        };
        let bearer_challenge = matches!(self, Self::InvalidBearerToken);
        let code = self.code();
        let message = self.to_string();
        let details = match self {
            Self::InvalidRequest { details, .. }
            | Self::Forbidden { details, .. }
            | Self::Conflict { details, .. } => details,
            _ => None,
        };
        let body = ErrorResponse {
            error: ErrorBody {
                code,
                message,
                details,
            },
        };

        let mut response = (status, Json(body)).into_response();
        if let Some(seconds) = retry_after {
            response
                .headers_mut()
                .insert(RETRY_AFTER, HeaderValue::from(seconds));
        }
        if bearer_challenge {
            response
                .headers_mut()
                .insert(WWW_AUTHENTICATE, INVALID_BEARER_TOKEN_CHALLENGE);
        }
        response
    }
}

fn retry_after_seconds(retry_after: Duration) -> u64 {
    let seconds = retry_after.as_secs() + u64::from(retry_after.subsec_nanos() > 0);
    seconds.max(1)
}

#[cfg(test)]
mod tests {
    use http_body_util::BodyExt;
    use serde_json::json;

    use super::*;

    #[test]
    fn rounds_retry_after_up_to_whole_seconds() {
        assert_eq!(retry_after_seconds(Duration::from_millis(1500)), 2);
        assert_eq!(retry_after_seconds(Duration::from_secs(30)), 30);
        assert_eq!(retry_after_seconds(Duration::ZERO), 1);
    }

    #[test]
    fn rate_limited_responses_carry_retry_after() {
        let response = ApiError::RateLimited {
            retry_after: Duration::from_secs(42),
        }
        .into_response();

        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(response.headers()[RETRY_AFTER], "42");
    }

    async fn response_body(error: ApiError) -> (StatusCode, Value) {
        let response = error.into_response();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    #[tokio::test]
    async fn serializes_details_only_when_present() {
        let mut details = ErrorDetails::new();
        details.insert("head_revision_id".to_owned(), json!("abc"));

        let (status, body) = response_body(ApiError::conflict_with_details(
            "conflict", "changed", details,
        ))
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(
            body,
            json!({
                "error": {
                    "code": "conflict",
                    "message": "changed",
                    "details": { "head_revision_id": "abc" }
                }
            })
        );

        let (_, body) = response_body(ApiError::invalid_request("invalid", "bad")).await;
        assert_eq!(
            body,
            json!({ "error": { "code": "invalid", "message": "bad" } })
        );
    }

    #[tokio::test]
    async fn hides_internal_error_sources() {
        let (status, body) =
            response_body(ApiError::internal(std::io::Error::other("secret detail"))).await;

        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            body,
            json!({
                "error": { "code": "internal_error", "message": "an internal error occurred" }
            })
        );
    }

    #[tokio::test]
    async fn reports_oversized_bodies() {
        let (status, body) = response_body(ApiError::PayloadTooLarge).await;

        assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(body["error"]["code"], "request_body_too_large");
    }
}
