// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use axum::{
    Router,
    extract::{Query, State, rejection::QueryRejection},
    http::HeaderMap,
    response::Response,
    routing::get,
};
use serde::{Deserialize, Serialize};

use super::{
    ArticleSearch, ArticleSearchPage, ArticleSearchResult, ExcerptSegment, SearchArticlesError,
    SearchCursor, SearchPageSize, search_articles,
};
use crate::{
    articles::{ArticleId, TextKind},
    caching::respond_with_public_json,
    content_language::{ContentLanguage, parse_language_filter},
    error::ApiError,
    state::AppState,
};

const BUSY_RETRY_AFTER: Duration = Duration::from_secs(1);
const UNAVAILABLE_RETRY_AFTER: Duration = Duration::from_secs(30);

pub(in crate::articles) fn routes() -> Router<AppState> {
    Router::new().route("/api/v1/search", get(search_published_articles))
}

#[derive(Deserialize)]
struct SearchQuery {
    q: Option<String>,
    language: Option<String>,
    cursor: Option<String>,
    limit: Option<String>,
}

#[derive(Serialize)]
struct ExcerptSegmentResponse<'a> {
    text: &'a str,
    r#match: bool,
}

impl<'a> From<&'a ExcerptSegment> for ExcerptSegmentResponse<'a> {
    fn from(segment: &'a ExcerptSegment) -> Self {
        Self {
            text: &segment.text,
            r#match: segment.is_match,
        }
    }
}

#[derive(Serialize)]
struct SearchResultResponse<'a> {
    id: ArticleId,
    slug: &'a str,
    language: ContentLanguage,
    text_kind: TextKind,
    title: &'a str,
    updated_at: &'a str,
    excerpt: Vec<ExcerptSegmentResponse<'a>>,
}

impl<'a> From<&'a ArticleSearchResult> for SearchResultResponse<'a> {
    fn from(article: &'a ArticleSearchResult) -> Self {
        Self {
            id: article.article_id,
            slug: &article.slug,
            language: article.language,
            text_kind: article.text_kind,
            title: &article.title,
            updated_at: &article.updated_at,
            excerpt: article
                .excerpt
                .iter()
                .map(ExcerptSegmentResponse::from)
                .collect(),
        }
    }
}

#[derive(Serialize)]
struct SearchResponse<'a> {
    articles: Vec<SearchResultResponse<'a>>,
    next_cursor: Option<SearchCursor>,
}

impl<'a> From<&'a ArticleSearchPage> for SearchResponse<'a> {
    fn from(page: &'a ArticleSearchPage) -> Self {
        Self {
            articles: page
                .articles
                .iter()
                .map(SearchResultResponse::from)
                .collect(),
            next_cursor: page.next_cursor,
        }
    }
}

impl From<SearchArticlesError> for ApiError {
    fn from(error: SearchArticlesError) -> Self {
        match error {
            SearchArticlesError::Busy => Self::ServiceBusy {
                retry_after: BUSY_RETRY_AFTER,
            },
            SearchArticlesError::NotConfigured => Self::ServiceUnavailable {
                code: "search_not_configured",
                message: "search is not configured on this server".to_owned(),
                retry_after: None,
            },
            SearchArticlesError::NotReady
            | SearchArticlesError::Outdated
            | SearchArticlesError::Engine(_) => {
                tracing::warn!(%error, "search is unavailable");
                Self::ServiceUnavailable {
                    code: "search_unavailable",
                    message: "search is temporarily unavailable, try again later".to_owned(),
                    retry_after: Some(UNAVAILABLE_RETRY_AFTER),
                }
            }
            SearchArticlesError::Database(error) => Self::internal(error),
        }
    }
}

async fn search_published_articles(
    State(state): State<AppState>,
    query: Result<Query<SearchQuery>, QueryRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let Query(query) = query.map_err(|_| {
        ApiError::invalid_request("invalid_query", "the query parameters are malformed")
    })?;
    let search = ArticleSearch::parse(query.q.as_deref().unwrap_or_default())
        .map_err(|error| ApiError::invalid_request("invalid_search", error))?
        .in_language(parse_language_filter(query.language.as_deref())?);
    let cursor = query
        .cursor
        .as_deref()
        .map(SearchCursor::parse)
        .transpose()
        .map_err(|error| ApiError::invalid_request("invalid_cursor", error))?;
    let page_size = SearchPageSize::parse(query.limit.as_deref())
        .map_err(|error| ApiError::invalid_request("invalid_limit", error))?;

    let permit = state.search.begin_search().await?;
    let page = tokio::spawn(async move {
        let _permit = permit;
        search_articles(&state.db, &state.search, &search, cursor, page_size).await
    })
    .await
    .map_err(ApiError::internal)??;
    respond_with_public_json(&headers, &SearchResponse::from(&page))
}
