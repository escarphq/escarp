// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Json, Router,
    extract::{
        Query, State,
        rejection::{JsonRejection, QueryRejection},
    },
    http::StatusCode,
    middleware,
    response::IntoResponse,
    routing::{get, post},
};
use serde::Deserialize;
use uuid::Uuid;

use super::service;
use crate::{
    accounts::{CsrfProtectedSession, CurrentSession},
    articles::handlers::{parse_page_query, parse_page_size, parse_timestamp_cursor},
    caching::forbid_storing_responses,
    error::ApiError,
    state::AppState,
};

pub(in crate::articles) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/account/notifications", get(show_notifications))
        .route(
            "/api/v1/account/notifications/unread-count",
            get(show_unread_count),
        )
        .route(
            "/api/v1/account/notifications/read",
            post(mark_requested_notifications_read),
        )
        .layer(middleware::map_response(forbid_storing_responses))
}

#[derive(Deserialize)]
struct NotificationQuery {
    cursor: Option<String>,
    limit: Option<String>,
    #[serde(default)]
    unread: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MarkReadRequest {
    until: Uuid,
}

async fn show_notifications(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    query: Result<Query<NotificationQuery>, QueryRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Query(query) = parse_page_query(query)?;
    let before = parse_timestamp_cursor(query.cursor.as_deref())?;
    let page_size = parse_page_size(query.limit.as_deref())?;
    let page =
        service::list_notifications(&state.db, session.user_id, before, query.unread, page_size)
            .await
            .map_err(ApiError::internal)?;
    Ok(Json(page))
}

async fn show_unread_count(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
) -> Result<impl IntoResponse, ApiError> {
    let unread = service::count_unread_notifications(&state.db, session.user_id)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(unread))
}

async fn mark_requested_notifications_read(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    body: Result<Json<MarkReadRequest>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let Json(request) = body.map_err(|_| {
        ApiError::invalid_request(
            "invalid_request_body",
            "the request body must be a JSON object with until",
        )
    })?;
    let is_known = service::mark_notifications_read(&state.db, session.user_id, request.until)
        .await
        .map_err(ApiError::internal)?;
    if is_known {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound)
    }
}
