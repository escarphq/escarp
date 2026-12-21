// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Json, Router,
    extract::{
        Path, Query, State,
        rejection::{PathRejection, QueryRejection},
    },
    http::StatusCode,
    middleware,
    response::IntoResponse,
    routing::get,
};
use serde::{Deserialize, Serialize};

use super::service;
use crate::{
    accounts::{CsrfProtectedSession, CurrentSession, IdentityId},
    articles::handlers::{
        parse_article_path, parse_page_query, parse_page_size, parse_timestamp_cursor,
    },
    caching::forbid_storing_responses,
    error::ApiError,
    state::AppState,
};

pub(in crate::articles) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/account/watchlist", get(show_watchlist))
        .route(
            "/api/v1/account/watchlist/{article}",
            get(show_watch_status)
                .put(watch_requested_article)
                .delete(unwatch_requested_article),
        )
        .layer(middleware::map_response(forbid_storing_responses))
}

#[derive(Deserialize)]
struct WatchlistQuery {
    cursor: Option<String>,
    limit: Option<String>,
}

#[derive(Serialize)]
struct WatchStatusResponse {
    watching: bool,
}

fn record_change_attempt(state: &AppState, account: IdentityId) -> Result<(), ApiError> {
    state
        .articles
        .record_watchlist_change(account)
        .map_err(|limited| ApiError::RateLimited {
            retry_after: limited.retry_after,
        })
}

async fn show_watchlist(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    query: Result<Query<WatchlistQuery>, QueryRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Query(query) = parse_page_query(query)?;
    let before = parse_timestamp_cursor(query.cursor.as_deref())?;
    let page_size = parse_page_size(query.limit.as_deref())?;
    let watchlist = service::list_watched_articles(&state.db, session.user_id, before, page_size)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(watchlist))
}

async fn show_watch_status(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    path: Result<Path<String>, PathRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let article = parse_article_path(path)?;
    let watching = service::is_article_watched(&state.db, session.user_id, &article).await?;
    Ok(Json(WatchStatusResponse { watching }))
}

async fn watch_requested_article(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    path: Result<Path<String>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let article = parse_article_path(path)?;
    record_change_attempt(&state, session.user_id)?;
    service::watch_article(&state.db, session.user_id, &article).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn unwatch_requested_article(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    path: Result<Path<String>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let article = parse_article_path(path)?;
    record_change_attempt(&state, session.user_id)?;
    service::unwatch_article(&state.db, session.user_id, &article).await?;
    Ok(StatusCode::NO_CONTENT)
}
