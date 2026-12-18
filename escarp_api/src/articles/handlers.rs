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
use escarp_core::document::{Document, DocumentError};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    ArticleId, ArticleLookup, ArticleRevision, CreateArticleError, FindArticleError,
    PublishRevisionError, RevisionId, RevisionMetadata, RevisionPage, RevisionPageSize,
    caching::respond_with_public_json, find_article, find_revision, list_revisions,
};
use crate::{accounts::IdentityId, error::ApiError, state::AppState};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/articles/{article}", get(get_article))
        .route(
            "/api/v1/articles/{article}/revisions",
            get(list_article_revisions),
        )
        .route(
            "/api/v1/articles/{article}/revisions/{revision}",
            get(get_article_revision),
        )
}

#[derive(Serialize)]
struct AuthorResponse<'a> {
    id: IdentityId,
    username: &'a str,
}

#[derive(Serialize)]
struct RevisionResponse<'a> {
    id: RevisionId,
    parent_id: Option<RevisionId>,
    author: AuthorResponse<'a>,
    summary: &'a str,
    created_at: &'a str,
}

impl<'a> From<&'a RevisionMetadata> for RevisionResponse<'a> {
    fn from(revision: &'a RevisionMetadata) -> Self {
        Self {
            id: revision.id,
            parent_id: revision.parent_id,
            author: AuthorResponse {
                id: revision.author.id,
                username: &revision.author.username,
            },
            summary: &revision.summary,
            created_at: &revision.created_at,
        }
    }
}

#[derive(Serialize)]
struct ArticleResponse<'a> {
    id: ArticleId,
    slug: &'a str,
    title: &'a str,
    revision: RevisionResponse<'a>,
    document: &'a Document,
}

impl<'a> From<&'a ArticleRevision> for ArticleResponse<'a> {
    fn from(article: &'a ArticleRevision) -> Self {
        Self {
            id: article.article_id,
            slug: &article.slug,
            title: &article.title,
            revision: RevisionResponse::from(&article.revision),
            document: &article.document,
        }
    }
}

#[derive(Serialize)]
struct RevisionListResponse<'a> {
    revisions: Vec<RevisionResponse<'a>>,
    next_cursor: Option<RevisionId>,
}

impl<'a> From<&'a RevisionPage> for RevisionListResponse<'a> {
    fn from(page: &'a RevisionPage) -> Self {
        Self {
            revisions: page.revisions.iter().map(RevisionResponse::from).collect(),
            next_cursor: page.next_cursor,
        }
    }
}

#[derive(Deserialize)]
struct RevisionListQuery {
    cursor: Option<String>,
    limit: Option<String>,
}

async fn get_article(
    State(state): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let Path(article) = path.map_err(|_| ApiError::NotFound)?;
    let article = ArticleLookup::parse(&article).ok_or(ApiError::NotFound)?;
    let article = find_article(&state.db, &article).await?;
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
    query: Result<Query<RevisionListQuery>, QueryRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let Path(article) = path.map_err(|_| ApiError::NotFound)?;
    let Query(query) = query.map_err(|_| {
        ApiError::invalid_request("invalid_query", "the query parameters are malformed")
    })?;
    let cursor = query
        .cursor
        .map(|cursor| Uuid::try_parse(&cursor).map(RevisionId::from))
        .transpose()
        .map_err(|_| {
            ApiError::invalid_request("invalid_cursor", "cursor must be a revision identifier")
        })?;
    let page_size = match query.limit {
        None => RevisionPageSize::default(),
        Some(limit) => limit
            .parse()
            .ok()
            .and_then(|limit| RevisionPageSize::new(limit).ok())
            .ok_or_else(|| {
                ApiError::invalid_request("invalid_limit", "limit must be between 1 and 100")
            })?,
    };
    let article = ArticleLookup::parse(&article).ok_or(ApiError::NotFound)?;

    let page = list_revisions(&state.db, &article, cursor, page_size).await?;
    respond_with_public_json(&headers, &RevisionListResponse::from(&page))
}

fn reject_document(error: DocumentError) -> ApiError {
    let message = match error.location() {
        Some(location) => format!("{error} (at {location})"),
        None => error.to_string(),
    };
    ApiError::invalid_request(error.code().as_str(), message)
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
            CreateArticleError::InvalidDocument(error) => reject_document(error),
            CreateArticleError::Database(error) => Self::internal(error),
        }
    }
}

impl From<PublishRevisionError> for ApiError {
    fn from(error: PublishRevisionError) -> Self {
        match error {
            PublishRevisionError::NotFound => Self::NotFound,
            PublishRevisionError::Conflict { head } => Self::conflict(
                "revision_conflict",
                format!(
                    "the article has changed since the base revision, the current revision is {}",
                    head.as_uuid()
                ),
            ),
            PublishRevisionError::InvalidTitle(error) => {
                Self::invalid_request("invalid_title", error)
            }
            PublishRevisionError::InvalidDocument(error) => reject_document(error),
            error => Self::internal(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::{http::StatusCode, response::IntoResponse};
    use http_body_util::BodyExt;
    use serde_json::{Value, json};

    use super::*;
    use crate::articles::ArticleTitleError;

    async fn status_and_code(error: ApiError) -> (StatusCode, String) {
        let response = error.into_response();
        let status = response.status();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let body: Value = serde_json::from_slice(&body).unwrap();
        (status, body["error"]["code"].as_str().unwrap().to_owned())
    }

    fn document_error() -> DocumentError {
        Document::from_value(json!({})).unwrap_err()
    }

    #[tokio::test]
    async fn maps_document_errors_to_their_stable_codes() {
        let (status, code) =
            status_and_code(CreateArticleError::InvalidDocument(document_error()).into()).await;

        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(code, "invalid_schema_version");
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
            assert_eq!(
                status_and_code(error.into()).await,
                (expected_status, expected_code.to_owned())
            );
        }
    }

    #[tokio::test]
    async fn maps_publishing_errors() {
        let head = RevisionId::generate();
        for (error, expected_status, expected_code) in [
            (
                PublishRevisionError::NotFound,
                StatusCode::NOT_FOUND,
                "not_found",
            ),
            (
                PublishRevisionError::Conflict { head },
                StatusCode::CONFLICT,
                "revision_conflict",
            ),
            (
                PublishRevisionError::InvalidDocument(document_error()),
                StatusCode::BAD_REQUEST,
                "invalid_schema_version",
            ),
        ] {
            assert_eq!(
                status_and_code(error.into()).await,
                (expected_status, expected_code.to_owned())
            );
        }
    }
}
