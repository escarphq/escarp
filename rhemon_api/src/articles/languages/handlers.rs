// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Router,
    extract::{
        Path, Query, State,
        rejection::{PathRejection, QueryRejection},
    },
    http::HeaderMap,
    response::Response,
    routing::get,
};
use serde::Serialize;
use uuid::Uuid;

use super::{
    ArticleLanguageChange, ArticleLanguageChangeId, ArticleLanguageChangePage,
    list_article_language_changes,
};
use crate::{
    articles::{
        ArticleId,
        handlers::{
            PageQuery, parse_article_path, parse_page_query, parse_page_size,
            respond_with_article_json,
        },
        responses::AuthorResponse,
    },
    content_language::ContentLanguage,
    error::ApiError,
    state::AppState,
};

pub(in crate::articles) fn routes() -> Router<AppState> {
    Router::new().route(
        "/api/v1/articles/{article}/language-changes",
        get(list_language_changes),
    )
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
                kind: change.actor_kind,
            },
            created_at: &change.created_at,
        }
    }
}

#[derive(Serialize)]
struct LanguageChangeListResponse<'a> {
    id: ArticleId,
    slug: &'a str,
    language: ContentLanguage,
    changes: Vec<LanguageChangeResponse<'a>>,
    next_cursor: Option<ArticleLanguageChangeId>,
}

impl<'a> From<&'a ArticleLanguageChangePage> for LanguageChangeListResponse<'a> {
    fn from(page: &'a ArticleLanguageChangePage) -> Self {
        Self {
            id: page.article_id,
            slug: &page.slug,
            language: page.language,
            changes: page
                .changes
                .iter()
                .map(LanguageChangeResponse::from)
                .collect(),
            next_cursor: page.next_cursor,
        }
    }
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
    respond_with_article_json(
        &headers,
        &article,
        page.language,
        &page.slug,
        &LanguageChangeListResponse::from(&page),
    )
}
