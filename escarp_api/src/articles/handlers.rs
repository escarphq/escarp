// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Json, Router,
    extract::{
        DefaultBodyLimit, FromRequest, Path, Query, Request, State,
        rejection::{PathRejection, QueryRejection},
    },
    handler::Handler,
    http::{
        HeaderMap, HeaderValue, StatusCode,
        header::{CACHE_CONTROL, LOCATION},
    },
    response::{IntoResponse, Response},
    routing::get,
};
use escarp_core::document::Document;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;
use uuid::Uuid;

use super::{
    ArticleCursor, ArticleId, ArticleLookup, ArticleRevision, ArticleSlug, PageSize, Publication,
    RevisionId, RevisionSummary,
    caching::respond_with_public_json,
    check_publishing_allowance, create_article,
    errors::{reject_document, reject_request_body},
    find_article, find_random_article, find_revision, list_articles, list_revisions,
    publish_revision,
    responses::{
        ArticleListResponse, ArticleResponse, RandomArticleResponse, RevisionListResponse,
    },
};
use crate::{accounts::CsrfProtectedSession, error::ApiError, state::AppState};

pub(crate) const MAX_WRITE_REQUEST_BYTES: usize = 8 * 1024 * 1024;
const NO_STORE: HeaderValue = HeaderValue::from_static("no-store");

pub(crate) fn routes() -> Router<AppState> {
    let write_limit = DefaultBodyLimit::max(MAX_WRITE_REQUEST_BYTES);
    Router::new()
        .route(
            "/api/v1/articles",
            get(list_published_articles).post(create_article_from_request.layer(write_limit)),
        )
        .route("/api/v1/articles/random", get(get_random_article))
        .route("/api/v1/articles/{article}", get(get_article))
        .route(
            "/api/v1/articles/{article}/revisions",
            get(list_article_revisions).post(publish_article_revision.layer(write_limit)),
        )
        .route(
            "/api/v1/articles/{article}/revisions/{revision}",
            get(get_article_revision),
        )
}

#[derive(Deserialize)]
struct PageQuery {
    cursor: Option<String>,
    limit: Option<String>,
}

#[derive(Deserialize)]
struct CreateArticleRequest {
    slug: String,
    #[serde(default)]
    summary: String,
    document: Value,
}

#[derive(Deserialize)]
struct PublishRevisionRequest {
    base_revision_id: Uuid,
    #[serde(default)]
    summary: String,
    document: Value,
}

fn parse_article_path(
    article: Result<Path<String>, PathRejection>,
) -> Result<ArticleLookup, ApiError> {
    let Path(article) = article.map_err(|_| ApiError::NotFound)?;
    ArticleLookup::parse(&article).ok_or(ApiError::NotFound)
}

async fn get_article(
    State(state): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let article = find_article(&state.db, &parse_article_path(path)?).await?;
    respond_with_public_json(&headers, &ArticleResponse::from(&article))
}

async fn get_article_revision(
    State(state): State<AppState>,
    path: Result<Path<(String, String)>, PathRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let Path((article, revision)) = path.map_err(|_| ApiError::NotFound)?;
    let article = ArticleLookup::parse(&article).ok_or(ApiError::NotFound)?;
    let revision = Uuid::try_parse(&revision)
        .map(RevisionId::from)
        .map_err(|_| ApiError::NotFound)?;
    let article = find_revision(&state.db, &article, revision).await?;
    respond_with_public_json(&headers, &ArticleResponse::from(&article))
}

async fn list_article_revisions(
    State(state): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    query: Result<Query<PageQuery>, QueryRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let article = parse_article_path(path)?;
    let Query(query) = parse_page_query(query)?;
    let cursor = query
        .cursor
        .map(|cursor| Uuid::try_parse(&cursor).map(RevisionId::from))
        .transpose()
        .map_err(|_| {
            ApiError::invalid_request("invalid_cursor", "cursor must be a revision identifier")
        })?;
    let page_size = parse_page_size(query.limit.as_deref())?;

    let page = list_revisions(&state.db, &article, cursor, page_size).await?;
    respond_with_public_json(&headers, &RevisionListResponse::from(&page))
}

async fn list_published_articles(
    State(state): State<AppState>,
    query: Result<Query<PageQuery>, QueryRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let Query(query) = parse_page_query(query)?;
    let cursor = query
        .cursor
        .as_deref()
        .map(ArticleCursor::parse)
        .transpose()
        .map_err(|error| ApiError::invalid_request("invalid_cursor", error))?;
    let page_size = parse_page_size(query.limit.as_deref())?;

    let page = list_articles(&state.db, cursor, page_size)
        .await
        .map_err(ApiError::internal)?;
    respond_with_public_json(&headers, &ArticleListResponse::from(&page))
}

async fn get_random_article(State(state): State<AppState>) -> Result<Response, ApiError> {
    let article = find_random_article(&state.db)
        .await
        .map_err(ApiError::internal)?;
    let response = match article {
        Some(article) => Json(RandomArticleResponse::from(&article)).into_response(),
        None => ApiError::NotFound.into_response(),
    };
    Ok(([(CACHE_CONTROL, NO_STORE)], response).into_response())
}

fn parse_page_query(
    query: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Query<PageQuery>, ApiError> {
    query.map_err(|_| {
        ApiError::invalid_request("invalid_query", "the query parameters are malformed")
    })
}

fn parse_page_size(limit: Option<&str>) -> Result<PageSize, ApiError> {
    let Some(limit) = limit else {
        return Ok(PageSize::default());
    };
    limit
        .parse()
        .ok()
        .and_then(|limit| PageSize::new(limit).ok())
        .ok_or_else(|| {
            ApiError::invalid_request("invalid_limit", "limit must be between 1 and 100")
        })
}

async fn create_article_from_request(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    request: Request,
) -> Result<Response, ApiError> {
    check_publishing_allowance(
        &state.db,
        session.user_id,
        Publication::Article,
        &state.articles.limits,
    )
    .await?;
    let _document_write = state.articles.begin_document_write()?;
    let request: CreateArticleRequest =
        read_write_request(request, &state, "slug, summary and document").await?;
    let slug = ArticleSlug::parse_for_new_article(&request.slug)
        .map_err(|error| ApiError::invalid_request("invalid_slug", error))?;
    let summary = parse_summary(&request.summary)?;
    let document = parse_document(request.document)?;

    let published = create_article(
        &state.db,
        session.user_id,
        &slug,
        &document,
        &summary,
        &state.articles.limits,
    )
    .await?;
    tracing::info!(
        article_id = %published.article_id.as_uuid(),
        revision_id = %published.revision_id.as_uuid(),
        "article created"
    );

    respond_published(&state, published.article_id, published.revision_id).await
}

async fn publish_article_revision(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<Response, ApiError> {
    let article = parse_article_path(path)?;
    check_publishing_allowance(
        &state.db,
        session.user_id,
        Publication::Revision,
        &state.articles.limits,
    )
    .await?;
    let _document_write = state.articles.begin_document_write()?;
    let request: PublishRevisionRequest =
        read_write_request(request, &state, "base_revision_id, summary and document").await?;
    let summary = parse_summary(&request.summary)?;
    let document = parse_document(request.document)?;

    let published = publish_revision(
        &state.db,
        &article,
        RevisionId::from(request.base_revision_id),
        session.user_id,
        &document,
        &summary,
        &state.articles.limits,
    )
    .await?;
    tracing::info!(
        article_id = %published.article_id.as_uuid(),
        revision_id = %published.revision_id.as_uuid(),
        "article revision published"
    );

    respond_published(&state, published.article_id, published.revision_id).await
}

async fn read_write_request<T: DeserializeOwned>(
    request: Request,
    state: &AppState,
    expected: &str,
) -> Result<T, ApiError> {
    let Json(body) = Json::<T>::from_request(request, state)
        .await
        .map_err(|rejection| reject_request_body(&rejection, expected))?;
    Ok(body)
}

fn parse_summary(summary: &str) -> Result<RevisionSummary, ApiError> {
    RevisionSummary::parse(summary)
        .map_err(|error| ApiError::invalid_request("invalid_summary", error))
}

fn parse_document(document: Value) -> Result<Document, ApiError> {
    Document::from_value(document).map_err(|error| reject_document(&error))
}

pub(crate) async fn respond_published(
    state: &AppState,
    article_id: ArticleId,
    revision_id: RevisionId,
) -> Result<Response, ApiError> {
    let article = find_revision(&state.db, &ArticleLookup::Id(article_id), revision_id).await?;
    let location = match article.revision.parent_id {
        None => format!("/api/v1/articles/{}", article_id.as_uuid()),
        Some(_) => format!(
            "/api/v1/articles/{}/revisions/{}",
            article_id.as_uuid(),
            revision_id.as_uuid()
        ),
    };
    respond_created(location, &article)
}

fn respond_created(location: String, article: &ArticleRevision) -> Result<Response, ApiError> {
    let location = HeaderValue::try_from(location).map_err(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        [(LOCATION, location), (CACHE_CONTROL, NO_STORE)],
        Json(ArticleResponse::from(article)),
    )
        .into_response())
}
