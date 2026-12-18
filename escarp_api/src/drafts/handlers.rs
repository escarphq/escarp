// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Json, Router,
    extract::{
        DefaultBodyLimit, FromRequest, Path, Query, Request, State,
        rejection::{PathRejection, QueryRejection},
    },
    handler::Handler,
    http::{HeaderValue, StatusCode, header::CACHE_CONTROL, header::LOCATION},
    middleware,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;
use uuid::Uuid;

use super::{
    DraftChanges, DraftId, DraftKind, DraftTarget, DraftVersion, create_draft, delete_draft,
    find_draft, find_publication_replay, list_drafts, publish_draft,
    responses::{DraftListResponse, DraftResponse, SavedDraftResponse},
    save_draft,
};
use crate::{
    accounts::{CsrfProtectedSession, CurrentSession, IdentityId},
    articles::{
        ArticleId, ArticleSlug, MAX_WRITE_REQUEST_BYTES, Publication, RevisionId, RevisionSummary,
        check_publishing_allowance, reject_request_body, respond_published,
    },
    error::ApiError,
    state::AppState,
};

const NO_STORE: HeaderValue = HeaderValue::from_static("no-store");

pub(crate) fn routes() -> Router<AppState> {
    let write_limit = DefaultBodyLimit::max(MAX_WRITE_REQUEST_BYTES);
    Router::new()
        .route(
            "/api/v1/drafts",
            get(list_own_drafts).post(create_draft_from_request.layer(write_limit)),
        )
        .route(
            "/api/v1/drafts/{draft}",
            get(get_draft)
                .put(save_draft_from_request.layer(write_limit))
                .delete(delete_draft_from_request),
        )
        .route(
            "/api/v1/drafts/{draft}/publish",
            post(publish_draft_from_request),
        )
        .layer(middleware::map_response(forbid_storing_responses))
}

async fn forbid_storing_responses(mut response: Response) -> Response {
    response.headers_mut().insert(CACHE_CONTROL, NO_STORE);
    response
}

#[derive(Deserialize)]
struct DraftListQuery {
    article: Option<Uuid>,
}

#[derive(Deserialize)]
struct VersionQuery {
    version: Option<String>,
}

#[derive(Deserialize)]
struct CreateDraftRequest {
    kind: String,
    article_id: Option<Uuid>,
    base_revision_id: Option<Uuid>,
    slug: Option<String>,
    document: Value,
}

#[derive(Deserialize)]
struct SaveDraftRequest {
    version: i64,
    document: Value,
    base_revision_id: Option<Uuid>,
    slug: Option<String>,
}

#[derive(Deserialize)]
struct PublishDraftRequest {
    version: i64,
    #[serde(default)]
    summary: String,
}

fn record_draft_write(state: &AppState, owner: IdentityId) -> Result<(), ApiError> {
    state
        .drafts
        .record_write(owner)
        .map_err(|limited| ApiError::RateLimited {
            retry_after: limited.retry_after,
        })
}

fn parse_draft_path(path: Result<Path<String>, PathRejection>) -> Result<DraftId, ApiError> {
    let Path(draft) = path.map_err(|_| ApiError::NotFound)?;
    Uuid::try_parse(&draft)
        .map(DraftId::from)
        .map_err(|_| ApiError::NotFound)
}

fn parse_version(version: i64) -> Result<DraftVersion, ApiError> {
    DraftVersion::new(version).ok_or_else(|| {
        ApiError::invalid_request("invalid_version", "version must be a positive integer")
    })
}

fn parse_slug(slug: &str) -> Result<ArticleSlug, ApiError> {
    ArticleSlug::parse_for_new_article(slug)
        .map_err(|error| ApiError::invalid_request("invalid_slug", error))
}

fn parse_target(request: &CreateDraftRequest) -> Result<DraftTarget, ApiError> {
    if DraftKind::parse(&request.kind) != Some(DraftKind::Article) {
        return Err(ApiError::invalid_request(
            "invalid_draft_kind",
            "kind must be article",
        ));
    }
    match (request.article_id, request.base_revision_id, &request.slug) {
        (None, None, slug) => Ok(DraftTarget::NewArticle {
            slug: slug.as_deref().map(parse_slug).transpose()?,
        }),
        (Some(article_id), Some(base_revision_id), None) => Ok(DraftTarget::Article {
            article_id: ArticleId::from(article_id),
            base_revision_id: RevisionId::from(base_revision_id),
        }),
        _ => Err(ApiError::invalid_request(
            "invalid_draft_target",
            "a draft needs article_id and base_revision_id for an existing article, \
             or neither for a new article, which may have a slug",
        )),
    }
}

async fn read_json<T: DeserializeOwned>(
    request: Request,
    state: &AppState,
    expected: &str,
) -> Result<T, ApiError> {
    let Json(body) = Json::<T>::from_request(request, state)
        .await
        .map_err(|rejection| reject_request_body(&rejection, expected))?;
    Ok(body)
}

async fn list_own_drafts(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    query: Result<Query<DraftListQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let Query(query) = query.map_err(|_| {
        ApiError::invalid_request("invalid_query", "the query parameters are malformed")
    })?;
    let drafts = list_drafts(
        &state.db,
        session.user_id,
        query.article.map(ArticleId::from),
    )
    .await
    .map_err(ApiError::internal)?;
    Ok(Json(DraftListResponse::from(drafts.as_slice())).into_response())
}

async fn get_draft(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    path: Result<Path<String>, PathRejection>,
) -> Result<Response, ApiError> {
    let draft = parse_draft_path(path)?;
    let _document_work = state.drafts.begin_document_work()?;
    let draft = find_draft(&state.db, session.user_id, draft).await?;
    Ok(Json(DraftResponse::from(&draft)).into_response())
}

async fn create_draft_from_request(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    request: Request,
) -> Result<Response, ApiError> {
    record_draft_write(&state, session.user_id)?;
    let _document_work = state.drafts.begin_document_work()?;
    let request: CreateDraftRequest = read_json(
        request,
        &state,
        "kind, article_id, base_revision_id, slug and document",
    )
    .await?;
    let target = parse_target(&request)?;

    let saved = create_draft(
        &state.db,
        session.user_id,
        target,
        request.document,
        &state.drafts.limits,
    )
    .await?;
    tracing::info!(draft_id = %saved.metadata.id.as_uuid(), "draft created");

    let location = HeaderValue::try_from(format!("/api/v1/drafts/{}", saved.metadata.id.as_uuid()))
        .map_err(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        [(LOCATION, location)],
        Json(SavedDraftResponse::from(&saved)),
    )
        .into_response())
}

async fn save_draft_from_request(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<Response, ApiError> {
    let draft = parse_draft_path(path)?;
    record_draft_write(&state, session.user_id)?;
    let _document_work = state.drafts.begin_document_work()?;
    let request: SaveDraftRequest = read_json(
        request,
        &state,
        "version, document, base_revision_id and slug",
    )
    .await?;
    let version = parse_version(request.version)?;
    let changes = DraftChanges {
        base_revision_id: request.base_revision_id.map(RevisionId::from),
        slug: request.slug.as_deref().map(parse_slug).transpose()?,
    };

    let saved = save_draft(
        &state.db,
        session.user_id,
        draft,
        version,
        request.document,
        changes,
        &state.drafts.limits,
    )
    .await?;
    Ok(Json(SavedDraftResponse::from(&saved)).into_response())
}

async fn delete_draft_from_request(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    path: Result<Path<String>, PathRejection>,
    query: Result<Query<VersionQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let draft = parse_draft_path(path)?;
    let Query(query) = query.map_err(|_| {
        ApiError::invalid_request("invalid_query", "the query parameters are malformed")
    })?;
    let version = query
        .version
        .and_then(|version| version.parse().ok())
        .and_then(DraftVersion::new)
        .ok_or_else(|| {
            ApiError::invalid_request("invalid_version", "version must be a positive integer")
        })?;

    delete_draft(&state.db, session.user_id, draft, version).await?;
    tracing::info!(draft_id = %draft.as_uuid(), "draft deleted");
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn publish_draft_from_request(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<Response, ApiError> {
    let draft = parse_draft_path(path)?;
    let request: PublishDraftRequest = read_json(request, &state, "version and summary").await?;
    let version = parse_version(request.version)?;
    let summary = RevisionSummary::parse(&request.summary)
        .map_err(|error| ApiError::invalid_request("invalid_summary", error))?;
    if let Some(replayed) =
        find_publication_replay(&state.db, session.user_id, draft, version, &summary).await?
    {
        return respond_published(&state, replayed.article_id, replayed.revision_id).await;
    }
    check_publishing_allowance(
        &state.db,
        session.user_id,
        Publication::Revision,
        &state.articles.limits,
    )
    .await?;
    let _document_write = state.articles.begin_document_write()?;

    let publication = publish_draft(
        &state.db,
        session.user_id,
        draft,
        version,
        &summary,
        &state.articles.limits,
    )
    .await?;
    tracing::info!(
        draft_id = %draft.as_uuid(),
        article_id = %publication.article_id.as_uuid(),
        revision_id = %publication.revision_id.as_uuid(),
        replayed = publication.replayed,
        "draft published"
    );
    respond_published(&state, publication.article_id, publication.revision_id).await
}
