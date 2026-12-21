// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Json, Router,
    extract::{
        Path, Query, Request, State,
        rejection::{PathRejection, QueryRejection},
    },
    http::{HeaderMap, HeaderValue, StatusCode, header::CACHE_CONTROL},
    response::{IntoResponse, Response},
    routing::{get, put},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use super::{
    ArticleTranslations, LinkTranslationError, TranslatedArticle, UnlinkTranslationError,
    link_article_translation, list_article_translations, unlink_article_translation,
};
use crate::{
    accounts::{ContributorSession, IdentityId},
    articles::{
        ArticleId,
        handlers::{
            parse_article_path, parse_page_query, read_write_request, respond_with_article_json,
        },
    },
    content_language::ContentLanguage,
    error::{ApiError, ErrorDetails},
    state::AppState,
};

const NO_STORE: HeaderValue = HeaderValue::from_static("no-store");

pub(in crate::articles) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/articles/{article}/translations",
            get(list_translations),
        )
        .route(
            "/api/v1/articles/{article}/translation-group",
            put(link_translation).delete(unlink_translation),
        )
}

#[derive(Deserialize)]
struct LinkTranslationRequest {
    article_id: Uuid,
}

#[derive(Deserialize)]
struct UnlinkTranslationQuery {
    group_id: Uuid,
}

#[derive(Serialize)]
pub(in crate::articles) struct TranslatedArticleResponse<'a> {
    article_id: ArticleId,
    language: ContentLanguage,
    slug: &'a str,
    title: &'a str,
}

impl<'a> From<&'a TranslatedArticle> for TranslatedArticleResponse<'a> {
    fn from(article: &'a TranslatedArticle) -> Self {
        Self {
            article_id: article.article_id,
            language: article.language,
            slug: &article.slug,
            title: &article.title,
        }
    }
}

#[derive(Serialize)]
struct ArticleTranslationsResponse<'a> {
    group_id: Option<Uuid>,
    translations: Vec<TranslatedArticleResponse<'a>>,
}

impl<'a> From<&'a ArticleTranslations> for ArticleTranslationsResponse<'a> {
    fn from(translations: &'a ArticleTranslations) -> Self {
        Self {
            group_id: translations.group_id,
            translations: translations
                .translations
                .iter()
                .map(TranslatedArticleResponse::from)
                .collect(),
        }
    }
}

fn details_of_article(article: ArticleId) -> ErrorDetails {
    let mut details = ErrorDetails::new();
    details.insert(
        "article_id".to_owned(),
        json!(article.as_uuid().to_string()),
    );
    details
}

pub(in crate::articles) fn reject_taken_language(
    error: &impl ToString,
    article: ArticleId,
) -> ApiError {
    ApiError::conflict_with_details(
        "translation_exists",
        error.to_string(),
        details_of_article(article),
    )
}

pub(crate) fn reject_undetermined_article(error: &impl ToString, article: ArticleId) -> ApiError {
    ApiError::invalid_request_with_details(
        "language_required",
        error.to_string(),
        details_of_article(article),
    )
}

impl From<LinkTranslationError> for ApiError {
    fn from(error: LinkTranslationError) -> Self {
        match error {
            LinkTranslationError::NotFound => Self::NotFound,
            LinkTranslationError::UnknownArticle => Self::invalid_request("unknown_article", error),
            LinkTranslationError::SameArticle => Self::invalid_request("same_article", error),
            LinkTranslationError::LanguageRequired { article } => {
                reject_undetermined_article(&error, article)
            }
            LinkTranslationError::TranslationExists { article } => {
                reject_taken_language(&error, article)
            }
            LinkTranslationError::GroupsDiffer => {
                Self::conflict("translation_groups_differ", error)
            }
            LinkTranslationError::LimitExceeded(exceeded) => Self::RateLimited {
                retry_after: exceeded.retry_after,
            },
            LinkTranslationError::AccountRestricted(restricted) => restricted.into(),
            LinkTranslationError::ArticleProtected(protected) => protected.into(),
            LinkTranslationError::Database(error) => Self::internal(error),
        }
    }
}

impl From<UnlinkTranslationError> for ApiError {
    fn from(error: UnlinkTranslationError) -> Self {
        match error {
            UnlinkTranslationError::NotFound => Self::NotFound,
            UnlinkTranslationError::GroupConflict => {
                Self::conflict("translation_group_conflict", error)
            }
            UnlinkTranslationError::LimitExceeded(exceeded) => Self::RateLimited {
                retry_after: exceeded.retry_after,
            },
            UnlinkTranslationError::AccountRestricted(restricted) => restricted.into(),
            UnlinkTranslationError::ArticleProtected(protected) => protected.into(),
            UnlinkTranslationError::Database(error) => Self::internal(error),
        }
    }
}

fn record_link_attempt(state: &AppState, account: IdentityId) -> Result<(), ApiError> {
    state
        .articles
        .record_translation_link(account)
        .map_err(|limited| ApiError::RateLimited {
            retry_after: limited.retry_after,
        })
}

async fn list_translations(
    State(state): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let article = parse_article_path(path)?;
    let translations = list_article_translations(&state.db, &article).await?;
    respond_with_article_json(
        &headers,
        &article,
        translations.requested.language,
        &translations.requested.slug,
        &ArticleTranslationsResponse::from(&translations),
    )
}

async fn link_translation(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<Response, ApiError> {
    let article = parse_article_path(path)?;
    record_link_attempt(&state, session.user_id)?;
    let request: LinkTranslationRequest = read_write_request(request, &state, "article_id").await?;

    link_article_translation(
        &state.db,
        &article,
        ArticleId::from(request.article_id),
        session.user_id,
    )
    .await?;
    let translations = list_article_translations(&state.db, &article).await?;
    Ok((
        [(CACHE_CONTROL, NO_STORE)],
        Json(ArticleTranslationsResponse::from(&translations)),
    )
        .into_response())
}

async fn unlink_translation(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    path: Result<Path<String>, PathRejection>,
    query: Result<Query<UnlinkTranslationQuery>, QueryRejection>,
) -> Result<StatusCode, ApiError> {
    let article = parse_article_path(path)?;
    let Query(query) = parse_page_query(query)?;
    record_link_attempt(&state, session.user_id)?;

    unlink_article_translation(&state.db, &article, query.group_id, session.user_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
