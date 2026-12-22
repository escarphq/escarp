// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Json, Router,
    extract::{
        DefaultBodyLimit, Path, Query, Request, State,
        rejection::{PathRejection, QueryRejection},
    },
    http::{
        HeaderMap, HeaderValue, StatusCode,
        header::{CACHE_CONTROL, LOCATION},
    },
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use super::{
    body::CommentBody,
    errors::reject_comment_field,
    models::{CommentCursor, CommentId, CommentListFilter, CommentState, ThreadPageSize},
    service::{self, CreatedComment},
};
use crate::{
    accounts::{
        ContributorSession, CsrfProtectedSession, CurrentSession, IdentityId, private_json,
    },
    articles::{
        ArticleLookup,
        handlers::{
            PageQuery, parse_article_path, parse_page_query, parse_page_size, read_write_request,
            respond_with_article_json,
        },
    },
    caching::respond_with_public_json,
    error::ApiError,
    rate_limit::RateLimited,
    redactions::{RedactionRegister, deliver_entries, register_unavailable},
    state::AppState,
};

const MAX_COMMENT_REQUEST_BYTES: usize = 64 * 1024;
const PRIVATE_NO_STORE: HeaderValue = HeaderValue::from_static("private, no-store");

pub(in crate::articles) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/articles/{article}/discussion",
            get(show_discussion),
        )
        .route(
            "/api/v1/articles/{article}/discussion/comments",
            post(create_comment_from_request),
        )
        .route(
            "/api/v1/comments/{comment_id}",
            get(show_comment)
                .patch(edit_own_comment)
                .delete(delete_own_comment),
        )
        .route("/api/v1/comments", get(list_comments_for_moderation))
        .route("/api/v1/comments/{comment_id}/replies", get(show_replies))
        .route(
            "/api/v1/comments/{comment_id}/moderation",
            get(show_comment_for_moderation),
        )
        .route(
            "/api/v1/comments/{comment_id}/removal",
            post(remove_comment).delete(restore_comment),
        )
        .layer(DefaultBodyLimit::max(MAX_COMMENT_REQUEST_BYTES))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateCommentRequest {
    id: Uuid,
    body: Value,
    parent_id: Option<Uuid>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EditCommentRequest {
    body: Value,
    version: i64,
}

#[derive(Deserialize)]
struct CommentListQuery {
    article: Option<String>,
    state: Option<String>,
    author: Option<String>,
    cursor: Option<String>,
    limit: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RemoveCommentRequest {
    erase: bool,
}

fn parse_comment_path(path: Result<Path<String>, PathRejection>) -> Result<CommentId, ApiError> {
    let Path(id) = path.map_err(|_| ApiError::NotFound)?;
    Uuid::try_parse(&id)
        .map(CommentId::from)
        .map_err(|_| ApiError::NotFound)
}

fn parse_cursor(cursor: Option<&str>) -> Result<Option<CommentCursor>, ApiError> {
    let invalid_cursor = || {
        ApiError::invalid_request(
            "invalid_cursor",
            "cursor must be a value returned as next_cursor",
        )
    };
    cursor
        .map(|cursor| CommentCursor::parse(cursor).ok_or_else(invalid_cursor))
        .transpose()
}

fn require_register(state: &AppState) -> Result<&RedactionRegister, ApiError> {
    state
        .redaction_register
        .as_deref()
        .ok_or_else(register_unavailable)
}

async fn deliver_removal(state: &AppState, register: &RedactionRegister, event: Option<Uuid>) {
    let Some(event) = event else { return };
    if let Err(error) = deliver_entries(&state.db, register, &[event]).await {
        tracing::error!(%error, entry_id = %event, "takedown register delivery failed");
    }
}

fn reject_limited(limited: RateLimited) -> ApiError {
    ApiError::RateLimited {
        retry_after: limited.retry_after,
    }
}

async fn show_discussion(
    State(state): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    query: Result<Query<PageQuery>, QueryRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let article = parse_article_path(path)?;
    let Query(query) = parse_page_query(query)?;
    let cursor = parse_cursor(query.cursor.as_deref())?;
    let page_size = ThreadPageSize::parse(query.limit.as_deref())
        .map_err(|error| ApiError::invalid_request("invalid_limit", error))?;

    let discussion = service::find_discussion(&state.db, &article, cursor, page_size).await?;
    respond_with_article_json(
        &headers,
        &article,
        discussion.article.language,
        &discussion.article.slug,
        &discussion,
    )
}

async fn show_comment(
    State(state): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let id = parse_comment_path(path)?;
    let comment = service::find_comment(&state.db, id)
        .await
        .map_err(ApiError::internal)?
        .ok_or(ApiError::NotFound)?;
    respond_with_public_json(&headers, &comment)
}

async fn show_replies(
    State(state): State<AppState>,
    path: Result<Path<String>, PathRejection>,
    query: Result<Query<PageQuery>, QueryRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let parent = parse_comment_path(path)?;
    let Query(query) = parse_page_query(query)?;
    let cursor = parse_cursor(query.cursor.as_deref())?;
    let page_size = parse_page_size(query.limit.as_deref())?;

    let page = service::find_replies(&state.db, parent, cursor, page_size)
        .await
        .map_err(ApiError::internal)?
        .ok_or(ApiError::NotFound)?;
    respond_with_public_json(&headers, &page)
}

async fn create_comment_from_request(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<Response, ApiError> {
    let article = parse_article_path(path)?;
    state
        .articles
        .record_comment_creation(session.user_id)
        .map_err(reject_limited)?;
    let request: CreateCommentRequest =
        read_write_request(request, &state, "id, body and parent_id").await?;
    let id = CommentId::from_client(request.id)
        .ok_or_else(|| reject_comment_field("id", "id must be a version 7 UUID"))?;
    let parent = request.parent_id.map(CommentId::from);
    let body = CommentBody::parse(request.body)?;

    let created =
        service::create_comment(&state.db, &article, session.user_id, id, parent, &body).await?;
    let comment = match created {
        CreatedComment::New(comment) => comment,
        CreatedComment::Repeated(comment) => return Ok(private_json(comment)),
    };
    tracing::info!(comment_id = %id.as_uuid(), "comment created");
    let location = HeaderValue::try_from(format!("/api/v1/comments/{}", id.as_uuid()))
        .map_err(ApiError::internal)?;
    Ok((
        StatusCode::CREATED,
        [(LOCATION, location)],
        private_json(comment),
    )
        .into_response())
}

async fn edit_own_comment(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<Response, ApiError> {
    let id = parse_comment_path(path)?;
    state
        .articles
        .record_comment_edit(session.user_id)
        .map_err(reject_limited)?;
    let request: EditCommentRequest =
        read_write_request(request, &state, "body and version").await?;
    let body = CommentBody::parse(request.body)?;

    let comment =
        service::edit_own_comment(&state.db, session.user_id, id, request.version, &body).await?;
    Ok(private_json(comment))
}

async fn delete_own_comment(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    path: Result<Path<String>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let id = parse_comment_path(path)?;
    let register = require_register(&state)?;
    let event = service::erase_own_comment(&state.db, session.user_id, id).await?;
    deliver_removal(&state, register, event).await;
    tracing::info!(comment_id = %id.as_uuid(), "comment deleted by its author");
    Ok(StatusCode::NO_CONTENT)
}

async fn show_comment_for_moderation(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    path: Result<Path<String>, PathRejection>,
) -> Result<Response, ApiError> {
    let id = parse_comment_path(path)?;
    let comment = service::find_comment_for_moderation(&state.db, session.user_id, id).await?;
    Ok(([(CACHE_CONTROL, PRIVATE_NO_STORE)], Json(comment)).into_response())
}

async fn list_comments_for_moderation(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    query: Result<Query<CommentListQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let Query(query) = parse_page_query(query)?;
    let invalid_query = |message| ApiError::invalid_request("invalid_query", message);
    let article = query
        .article
        .as_deref()
        .map(|article| {
            ArticleLookup::parse(article)
                .ok_or_else(|| invalid_query("article must be an article id or language:slug"))
        })
        .transpose()?;
    let state_filter = query
        .state
        .as_deref()
        .map(|value| {
            CommentState::parse(value)
                .ok_or_else(|| invalid_query("state must be visible, removed or erased"))
        })
        .transpose()?;
    let author = query
        .author
        .as_deref()
        .map(|author| {
            Uuid::try_parse(author)
                .map(IdentityId::from_uuid)
                .map_err(|_| invalid_query("author must be an identity id"))
        })
        .transpose()?;
    let cursor = parse_cursor(query.cursor.as_deref())?;
    let page_size = parse_page_size(query.limit.as_deref())?;
    let filter = CommentListFilter {
        state: state_filter,
        author,
    };
    let page = service::list_comments_for_moderation(
        &state.db,
        session.user_id,
        article.as_ref(),
        &filter,
        cursor,
        page_size,
    )
    .await?;
    Ok(([(CACHE_CONTROL, PRIVATE_NO_STORE)], Json(page)).into_response())
}

async fn remove_comment(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Result<Response, ApiError> {
    let id = parse_comment_path(path)?;
    let request: RemoveCommentRequest = read_write_request(request, &state, "erase").await?;
    let register = require_register(&state)?;
    let removed = service::remove_comment(&state.db, session.user_id, id, request.erase).await?;
    deliver_removal(&state, register, removed.removal_event).await;
    Ok(private_json(removed.comment))
}

async fn restore_comment(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    path: Result<Path<String>, PathRejection>,
) -> Result<Response, ApiError> {
    let id = parse_comment_path(path)?;
    let register = require_register(&state)?;
    let restored = service::restore_comment(&state.db, session.user_id, id).await?;
    deliver_removal(&state, register, restored.removal_event).await;
    Ok(private_json(restored.comment))
}
