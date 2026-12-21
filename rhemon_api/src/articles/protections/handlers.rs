// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Json, Router,
    extract::{
        Path, Query, State,
        rejection::{JsonRejection, PathRejection, QueryRejection},
    },
    http::{
        HeaderMap, HeaderValue, StatusCode,
        header::{CACHE_CONTROL, VARY},
    },
    response::{IntoResponse, Response},
    routing::get,
};

use super::service::{self, ProtectionError};
use crate::{
    accounts::{ContributorSession, CurrentSession, private_json},
    articles::handlers::{parse_article_path, respond_with_article_json},
    error::ApiError,
    moderation::{
        HistoryQuery, ListQuery, ModerationNotice, NoticeField, NoticeRequest, parse_history_query,
        parse_list_query, read_moderation_body,
    },
    state::AppState,
};

const INVALID_PROTECTION: &str = "invalid_protection";
const PRIVATE_NO_STORE: HeaderValue = HeaderValue::from_static("private, no-store");
const COOKIE_DEPENDENT: HeaderValue = HeaderValue::from_static("cookie");

pub(in crate::articles) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/articles/{article}/protection",
            get(show_protection)
                .put(set_protection)
                .delete(remove_protection),
        )
        .route(
            "/api/v1/articles/{article}/protections",
            get(show_article_protections),
        )
        .route("/api/v1/protections", get(show_protections))
}

impl From<ProtectionError> for ApiError {
    fn from(error: ProtectionError) -> Self {
        match error {
            ProtectionError::NotFound => Self::NotFound,
            ProtectionError::ExpiryNotInFuture => NoticeField::ExpiresAt.reject(INVALID_PROTECTION),
            ProtectionError::Authority(error) => error.into(),
            ProtectionError::Database(error) => Self::internal(error),
        }
    }
}

async fn show_protection(
    State(state): State<AppState>,
    session: Option<CurrentSession>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let lookup = parse_article_path(path)?;
    let viewer = session.map(|CurrentSession(session)| session.user_id);
    let status = service::find_protection_status(&state.db, &lookup, viewer).await?;
    let mut response = if viewer.is_some() {
        ([(CACHE_CONTROL, PRIVATE_NO_STORE)], Json(status)).into_response()
    } else {
        respond_with_article_json(
            &headers,
            &lookup,
            status.article.language,
            &status.article.slug,
            &status,
        )?
    };
    response.headers_mut().insert(VARY, COOKIE_DEPENDENT);
    Ok(response)
}

async fn set_protection(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    path: Result<Path<String>, PathRejection>,
    body: Result<Json<NoticeRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    let article = parse_article_path(path)?;
    let request = read_moderation_body(body, "reason, internal_note and expires_at")?;
    let notice =
        ModerationNotice::parse(request).map_err(|field| field.reject(INVALID_PROTECTION))?;

    let protected = service::protect_article(&state.db, session.user_id, &article, &notice).await?;
    tracing::info!(protection_id = %protected.protection.id, "article protected");
    Ok(private_json(protected))
}

async fn remove_protection(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    path: Result<Path<String>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let article = parse_article_path(path)?;
    service::lift_protection(&state.db, session.user_id, &article).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn show_article_protections(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    path: Result<Path<String>, PathRejection>,
    query: Result<Query<HistoryQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let article = parse_article_path(path)?;
    let page = parse_history_query(query)?;
    let history =
        service::list_article_protections(&state.db, session.user_id, &article, page).await?;
    Ok(private_json(history))
}

async fn show_protections(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    query: Result<Query<ListQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let (filter, page) = parse_list_query(query)?;
    let protections = service::list_protections(&state.db, session.user_id, filter, page).await?;
    Ok(private_json(protections))
}
