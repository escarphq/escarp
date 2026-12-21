// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Json, Router,
    extract::{Path, State, rejection::PathRejection},
    http::{HeaderValue, header::CACHE_CONTROL},
    response::{IntoResponse, Response},
    routing::get,
};

use super::{ArticleLookup, handlers::parse_article_path, repository};
use crate::{
    accounts::{CurrentSession, IdentityId},
    error::ApiError,
    licences::{ConsentStatus, article_consent_status},
    state::AppState,
};

const NO_STORE: HeaderValue = HeaderValue::from_static("no-store");

pub(super) fn routes() -> Router<AppState> {
    Router::new().route(
        "/api/v1/articles/{article}/licence-consent",
        get(show_licence_consent),
    )
}

async fn show_licence_consent(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    path: Result<Path<String>, PathRejection>,
) -> Result<Response, ApiError> {
    let article = parse_article_path(path)?;
    let status = find_licence_consent_status(&state, &article, session.user_id).await?;
    Ok(([(CACHE_CONTROL, NO_STORE)], Json(status)).into_response())
}

async fn find_licence_consent_status(
    state: &AppState,
    article: &ArticleLookup,
    account: IdentityId,
) -> Result<ConsentStatus, ApiError> {
    let mut connection = state.db.acquire().await.map_err(ApiError::internal)?;
    let head = repository::find_article_head(&mut connection, article)
        .await
        .map_err(ApiError::internal)?
        .ok_or(ApiError::NotFound)?;
    article_consent_status(&mut *connection, account.as_uuid(), head.id.as_uuid())
        .await
        .map_err(ApiError::internal)
}
