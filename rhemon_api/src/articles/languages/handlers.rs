// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Router,
    extract::{
        Path, Query, Request, State,
        rejection::{PathRejection, QueryRejection},
    },
    http::{HeaderMap, StatusCode},
    response::Response,
    routing::{get, put},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use super::{
    ArticleLanguageChange, ArticleLanguageChangeId, ArticleLanguageChangePage,
    ChangeArticleLanguageError, change_article_language, list_article_language_changes,
};
use crate::{
    accounts::CsrfProtectedSession,
    articles::{
        handlers::{
            PageQuery, parse_article_path, parse_page_query, parse_page_size, read_write_request,
        },
        responses::AuthorResponse,
    },
    caching::respond_with_public_json,
    content_language::{ContentLanguage, parse_requested_language},
    error::{ApiError, ErrorDetails},
    state::AppState,
};

pub(in crate::articles) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/articles/{article}/language",
            put(change_language_from_request),
        )
        .route(
            "/api/v1/articles/{article}/language-changes",
            get(list_language_changes),
        )
}

#[derive(Deserialize)]
struct ChangeLanguageRequest {
    language: String,
    expected_language: String,
}

#[derive(Serialize)]
struct LanguageChangeResponse<'a> {
    id: ArticleLanguageChangeId,
    previous_language: ContentLanguage,
    language: ContentLanguage,
    changed_by: AuthorResponse<'a>,
    created_at: &'a str,
}

impl<'a> From<&'a ArticleLanguageChange> for LanguageChangeResponse<'a> {
    fn from(change: &'a ArticleLanguageChange) -> Self {
        Self {
            id: change.id,
            previous_language: change.previous_language,
            language: change.language,
            changed_by: AuthorResponse {
                id: change.actor_id,
                username: &change.actor_username,
            },
            created_at: &change.created_at,
        }
    }
}

#[derive(Serialize)]
struct LanguageChangeListResponse<'a> {
    changes: Vec<LanguageChangeResponse<'a>>,
    next_cursor: Option<ArticleLanguageChangeId>,
}

impl<'a> From<&'a ArticleLanguageChangePage> for LanguageChangeListResponse<'a> {
    fn from(page: &'a ArticleLanguageChangePage) -> Self {
        Self {
            changes: page
                .changes
                .iter()
                .map(LanguageChangeResponse::from)
                .collect(),
            next_cursor: page.next_cursor,
        }
    }
}

impl From<ChangeArticleLanguageError> for ApiError {
    fn from(error: ChangeArticleLanguageError) -> Self {
        match error {
            ChangeArticleLanguageError::NotFound => Self::NotFound,
            ChangeArticleLanguageError::Undetermined => {
                Self::invalid_request("invalid_language", error)
            }
            ChangeArticleLanguageError::Conflict { current } => {
                let mut details = ErrorDetails::new();
                details.insert("current_language".to_owned(), json!(current));
                Self::conflict_with_details("language_conflict", error.to_string(), details)
            }
            ChangeArticleLanguageError::Database(error) => Self::internal(error),
        }
    }
}

async fn change_language_from_request(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<StatusCode, ApiError> {
    let article = parse_article_path(path)?;
    state
        .articles
        .record_language_change(session.user_id)
        .map_err(|limited| ApiError::RateLimited {
            retry_after: limited.retry_after,
        })?;
    let request: ChangeLanguageRequest =
        read_write_request(request, &state, "language and expected_language").await?;

    change_article_language(
        &state.db,
        &article,
        parse_requested_language(&request.expected_language)?,
        parse_requested_language(&request.language)?,
        session.user_id,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_language_changes(
    State(state): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    query: Result<Query<PageQuery>, QueryRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let article = parse_article_path(path)?;
    let Query(query) = parse_page_query(query)?;
    let cursor = query
        .cursor
        .map(|cursor| Uuid::try_parse(&cursor).map(ArticleLanguageChangeId::from))
        .transpose()
        .map_err(|_| {
            ApiError::invalid_request(
                "invalid_cursor",
                "cursor must be a value returned as next_cursor",
            )
        })?;
    let page_size = parse_page_size(query.limit.as_deref())?;

    let page = list_article_language_changes(&state.db, &article, cursor, page_size).await?;
    respond_with_public_json(&headers, &LanguageChangeListResponse::from(&page))
}
