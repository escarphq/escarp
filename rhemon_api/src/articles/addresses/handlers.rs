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
    AddressChangeReason, ArticleAddressChange, ArticleAddressChangeId, ArticleAddressChangePage,
    ArticleSlugChange, ChangeArticleAddressError, change_article_language, change_article_slug,
    list_article_address_changes,
};
use crate::{
    accounts::{ContributorSession, IdentityId},
    articles::{
        ArticleId, ArticleSlug, ArticleSlugError,
        handlers::{
            PageQuery, parse_article_path, parse_page_query, parse_page_size, read_write_request,
            respond_with_article_json,
        },
        responses::AuthorResponse,
        translations::reject_taken_language,
    },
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
            "/api/v1/articles/{article}/slug",
            put(change_slug_from_request),
        )
        .route(
            "/api/v1/articles/{article}/address-changes",
            get(list_address_changes),
        )
}

#[derive(Deserialize)]
struct ChangeLanguageRequest {
    language: String,
    expected_language: String,
    slug: Option<String>,
    expected_slug: Option<String>,
    reason: Option<String>,
}

#[derive(Deserialize)]
struct ChangeSlugRequest {
    slug: String,
    expected_slug: String,
    expected_language: String,
    reason: String,
}

#[derive(Serialize)]
struct AddressChangeResponse<'a> {
    id: ArticleAddressChangeId,
    previous_language: ContentLanguage,
    previous_address_id: Uuid,
    previous_slug: Option<&'a str>,
    language: ContentLanguage,
    address_id: Uuid,
    slug: Option<&'a str>,
    reason: Option<&'a str>,
    reason_redacted: bool,
    changed_by: Option<AuthorResponse<'a>>,
    created_at: &'a str,
}

impl<'a> From<&'a ArticleAddressChange> for AddressChangeResponse<'a> {
    fn from(change: &'a ArticleAddressChange) -> Self {
        Self {
            id: change.id,
            previous_language: change.previous_language,
            previous_address_id: change.previous_address_id,
            previous_slug: change.previous_slug.as_deref(),
            language: change.language,
            address_id: change.address_id,
            slug: change.slug.as_deref(),
            reason: change.reason.as_deref(),
            reason_redacted: change.reason_redacted,
            changed_by: change
                .actor_id
                .zip(change.actor_username.as_deref())
                .zip(change.actor_kind)
                .map(|((id, username), kind)| AuthorResponse { id, username, kind }),
            created_at: &change.created_at,
        }
    }
}

#[derive(Serialize)]
struct AddressChangeListResponse<'a> {
    id: ArticleId,
    slug: &'a str,
    language: ContentLanguage,
    changes: Vec<AddressChangeResponse<'a>>,
    next_cursor: Option<ArticleAddressChangeId>,
}

impl<'a> From<&'a ArticleAddressChangePage> for AddressChangeListResponse<'a> {
    fn from(page: &'a ArticleAddressChangePage) -> Self {
        Self {
            id: page.article_id,
            slug: &page.slug,
            language: page.language,
            changes: page
                .changes
                .iter()
                .map(AddressChangeResponse::from)
                .collect(),
            next_cursor: page.next_cursor,
        }
    }
}

impl From<ChangeArticleAddressError> for ApiError {
    fn from(error: ChangeArticleAddressError) -> Self {
        match error {
            ChangeArticleAddressError::NotFound => Self::NotFound,
            ChangeArticleAddressError::Undetermined => {
                Self::invalid_request("invalid_language", error)
            }
            ChangeArticleAddressError::LanguageRequired => {
                Self::invalid_request("language_required", error)
            }
            ChangeArticleAddressError::LanguageConflict { current } => {
                let mut details = ErrorDetails::new();
                details.insert("current_language".to_owned(), json!(current));
                Self::conflict_with_details("language_conflict", error.to_string(), details)
            }
            ChangeArticleAddressError::SlugConflict { ref current } => {
                let mut details = ErrorDetails::new();
                details.insert("current_slug".to_owned(), json!(current));
                Self::conflict_with_details("slug_conflict", error.to_string(), details)
            }
            ChangeArticleAddressError::SlugTaken => Self::conflict("slug_taken", error),
            ChangeArticleAddressError::TranslationExists { article } => {
                reject_taken_language(&error, article)
            }
            ChangeArticleAddressError::AccountLimitExceeded(exceeded) => Self::RateLimited {
                retry_after: exceeded.retry_after,
            },
            ChangeArticleAddressError::ArticleLimitExceeded(exceeded) => Self::LimitReached {
                code: "article_address_limit",
                message: error.to_string(),
                retry_after: exceeded.retry_after,
            },
            ChangeArticleAddressError::AccountRestricted(restricted) => restricted.into(),
            ChangeArticleAddressError::ArticleProtected(protected) => protected.into(),
            ChangeArticleAddressError::Database(error) => Self::internal(error),
        }
    }
}

fn record_change_attempt(state: &AppState, account: IdentityId) -> Result<(), ApiError> {
    state
        .articles
        .record_address_change(account)
        .map_err(|limited| ApiError::RateLimited {
            retry_after: limited.retry_after,
        })
}

fn parse_slug_change(
    slug: &str,
    expected: &str,
    reason: &str,
) -> Result<ArticleSlugChange, ApiError> {
    let reject_slug = |error: ArticleSlugError| ApiError::invalid_request("invalid_slug", error);
    Ok(ArticleSlugChange {
        expected: ArticleSlug::parse(expected).map_err(reject_slug)?,
        slug: ArticleSlug::parse_for_claim(slug).map_err(reject_slug)?,
        reason: AddressChangeReason::parse(reason)
            .map_err(|error| ApiError::invalid_request("invalid_reason", error))?,
    })
}

async fn change_language_from_request(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<StatusCode, ApiError> {
    let article = parse_article_path(path)?;
    record_change_attempt(&state, session.user_id)?;
    let request: ChangeLanguageRequest =
        read_write_request(request, &state, "language and expected_language").await?;
    let slug = match (&request.slug, &request.expected_slug, &request.reason) {
        (None, None, None) => None,
        (Some(slug), Some(expected), Some(reason)) => {
            Some(parse_slug_change(slug, expected, reason)?)
        }
        _ => {
            return Err(ApiError::invalid_request(
                "invalid_request_body",
                "a new slug requires slug, expected_slug and reason together",
            ));
        }
    };

    change_article_language(
        &state.db,
        &article,
        parse_requested_language(&request.expected_language)?,
        parse_requested_language(&request.language)?,
        slug.as_ref(),
        session.user_id,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn change_slug_from_request(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<StatusCode, ApiError> {
    let article = parse_article_path(path)?;
    record_change_attempt(&state, session.user_id)?;
    let request: ChangeSlugRequest = read_write_request(
        request,
        &state,
        "slug, expected_slug, expected_language and reason",
    )
    .await?;

    change_article_slug(
        &state.db,
        &article,
        parse_requested_language(&request.expected_language)?,
        &parse_slug_change(&request.slug, &request.expected_slug, &request.reason)?,
        session.user_id,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_address_changes(
    State(state): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    query: Result<Query<PageQuery>, QueryRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let article = parse_article_path(path)?;
    let Query(query) = parse_page_query(query)?;
    let cursor = query
        .cursor
        .map(|cursor| Uuid::try_parse(&cursor).map(ArticleAddressChangeId::from))
        .transpose()
        .map_err(|_| {
            ApiError::invalid_request(
                "invalid_cursor",
                "cursor must be a value returned as next_cursor",
            )
        })?;
    let page_size = parse_page_size(query.limit.as_deref())?;

    let page = list_article_address_changes(&state.db, &article, cursor, page_size).await?;
    respond_with_article_json(
        &headers,
        &article,
        page.language,
        &page.slug,
        &AddressChangeListResponse::from(&page),
    )
}
