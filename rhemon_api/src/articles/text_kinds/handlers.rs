// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Json, Router,
    extract::{Path, Request, State, rejection::PathRejection},
    http::{HeaderValue, header::CACHE_CONTROL},
    response::{IntoResponse, Response},
    routing::put,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{ChangeTextKindError, TextKind, change_article_text_kind, parse_requested_text_kind};
use crate::{
    accounts::{ContributorSession, IdentityId},
    articles::{
        ArticleId,
        handlers::{parse_article_path, read_write_request},
    },
    error::{ApiError, ErrorDetails},
    state::AppState,
};

const NO_STORE: HeaderValue = HeaderValue::from_static("no-store");

pub(in crate::articles) fn routes() -> Router<AppState> {
    Router::new().route(
        "/api/v1/articles/{article}/text-kind",
        put(change_text_kind_from_request),
    )
}

#[derive(Deserialize)]
struct ChangeTextKindRequest {
    text_kind: String,
    expected_kind: String,
}

#[derive(Serialize)]
struct ChangedTextKindResponse {
    id: ArticleId,
    text_kind: TextKind,
}

impl From<ChangeTextKindError> for ApiError {
    fn from(error: ChangeTextKindError) -> Self {
        match error {
            ChangeTextKindError::NotFound => Self::NotFound,
            ChangeTextKindError::Conflict { current } => {
                let mut details = ErrorDetails::new();
                details.insert("current".to_owned(), json!(current));
                Self::conflict_with_details("text_kind_conflict", error.to_string(), details)
            }
            ChangeTextKindError::AccountLimitExceeded(exceeded)
            | ChangeTextKindError::ArticleLimitExceeded(exceeded) => Self::RateLimited {
                retry_after: exceeded.retry_after,
            },
            ChangeTextKindError::AccountRestricted(restricted) => restricted.into(),
            ChangeTextKindError::ArticleProtected(protected) => protected.into(),
            ChangeTextKindError::Database(error) => Self::internal(error),
        }
    }
}

fn record_change_attempt(state: &AppState, account: IdentityId) -> Result<(), ApiError> {
    state
        .articles
        .record_text_kind_change(account)
        .map_err(|limited| ApiError::RateLimited {
            retry_after: limited.retry_after,
        })
}

async fn change_text_kind_from_request(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<Response, ApiError> {
    let article = parse_article_path(path)?;
    record_change_attempt(&state, session.user_id)?;
    let request: ChangeTextKindRequest =
        read_write_request(request, &state, "text_kind and expected_kind").await?;
    let expected = parse_requested_text_kind(&request.expected_kind)?;
    let text_kind = parse_requested_text_kind(&request.text_kind)?;

    let id =
        change_article_text_kind(&state.db, &article, expected, text_kind, session.user_id).await?;
    Ok((
        [(CACHE_CONTROL, NO_STORE)],
        Json(ChangedTextKindResponse { id, text_kind }),
    )
        .into_response())
}
