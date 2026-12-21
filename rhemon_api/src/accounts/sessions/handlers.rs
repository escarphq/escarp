// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Json, Router,
    extract::{Path, State},
    http::{
        HeaderValue, StatusCode,
        header::{CACHE_CONTROL, SET_COOKIE},
    },
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use serde::Serialize;

use super::{
    extract::{CsrfProtectedSession, CurrentSession},
    models::{SessionId, SessionView},
    service::{
        end_session, find_session, list_sessions, revoke_all_sessions, revoke_other_sessions,
        revoke_session,
    },
};
use crate::{
    accounts::users::{Account, find_account},
    error::ApiError,
    instance::is_admitted,
    state::AppState,
};

const NO_STORE: HeaderValue = HeaderValue::from_static("no-store");

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/account", get(show_account))
        .route("/api/v1/auth/session", get(show_current_session))
        .route("/api/v1/auth/logout", post(log_out))
        .route(
            "/api/v1/auth/sessions",
            get(show_sessions).delete(log_out_everywhere),
        )
        .route("/api/v1/auth/sessions/others", delete(log_out_elsewhere))
        .route("/api/v1/auth/sessions/{id}", delete(revoke_one_session))
}

pub(crate) fn private_json<T: Serialize>(body: T) -> Response {
    ([(CACHE_CONTROL, NO_STORE)], Json(body)).into_response()
}

async fn show_account(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
) -> Result<Response, ApiError> {
    let account = find_account(&state.db, session.user_id)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| {
            ApiError::unauthenticated("unauthenticated", "a valid session is required")
        })?;
    Ok(private_json(AccountResponse { account }))
}

#[derive(Serialize)]
struct AccountResponse {
    account: Account,
}

#[derive(Serialize)]
struct CurrentSessionResponse {
    session: SessionView,
    csrf_token: String,
    admitted: bool,
}

async fn show_current_session(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
) -> Result<Response, ApiError> {
    let summary = find_session(&state.db, session.id)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| {
            ApiError::unauthenticated("unauthenticated", "a valid session is required")
        })?;
    let admitted = is_admitted(&state.db, session.user_id)
        .await
        .map_err(ApiError::internal)?;
    Ok(private_json(CurrentSessionResponse {
        session: SessionView {
            summary,
            current: true,
        },
        csrf_token: session.token.csrf_token(),
        admitted,
    }))
}

#[derive(Serialize)]
struct SessionListResponse {
    sessions: Vec<SessionView>,
}

async fn show_sessions(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
) -> Result<Response, ApiError> {
    let sessions = list_sessions(&state.db, &state.sessions, session.user_id)
        .await
        .map_err(ApiError::internal)?
        .into_iter()
        .map(|summary| SessionView {
            current: summary.id == session.id,
            summary,
        })
        .collect();
    Ok(private_json(SessionListResponse { sessions }))
}

async fn log_out(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
) -> Result<Response, ApiError> {
    end_session(&state.db, &session)
        .await
        .map_err(ApiError::internal)?;
    tracing::info!(identity_id = %session.user_id.as_uuid(), "session ended");
    Ok(clear_session_cookie(&state))
}

async fn log_out_everywhere(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
) -> Result<Response, ApiError> {
    let revoked = revoke_all_sessions(&state.db, session.user_id)
        .await
        .map_err(ApiError::internal)?;
    tracing::info!(
        identity_id = %session.user_id.as_uuid(),
        revoked,
        "all sessions revoked"
    );
    Ok(clear_session_cookie(&state))
}

#[derive(Serialize)]
struct RevokedSessionsResponse {
    revoked_sessions: u64,
}

async fn log_out_elsewhere(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
) -> Result<Response, ApiError> {
    let revoked_sessions = revoke_other_sessions(&state.db, session.user_id, session.id)
        .await
        .map_err(ApiError::internal)?;
    tracing::info!(
        identity_id = %session.user_id.as_uuid(),
        revoked = revoked_sessions,
        "other sessions revoked"
    );
    Ok(private_json(RevokedSessionsResponse { revoked_sessions }))
}

async fn revoke_one_session(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let id = SessionId::parse(&id).ok_or(ApiError::NotFound)?;
    let revoked = revoke_session(&state.db, session.user_id, id)
        .await
        .map_err(ApiError::internal)?;
    if !revoked {
        return Err(ApiError::NotFound);
    }
    tracing::info!(identity_id = %session.user_id.as_uuid(), "session revoked");
    if id == session.id {
        return Ok(clear_session_cookie(&state));
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

fn clear_session_cookie(state: &AppState) -> Response {
    (
        StatusCode::NO_CONTENT,
        [(SET_COOKIE, state.sessions.cookie.clear())],
    )
        .into_response()
}
