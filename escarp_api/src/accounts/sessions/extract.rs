// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    extract::{FromRequestParts, OptionalFromRequestParts},
    http::{HeaderName, request::Parts},
};

use super::{models::AuthenticatedSession, service::authenticate_session};
use crate::{error::ApiError, state::AppState};

const CSRF_TOKEN_HEADER: HeaderName = HeaderName::from_static("x-csrf-token");

pub(crate) struct CurrentSession(pub(crate) AuthenticatedSession);

impl FromRequestParts<AppState> for CurrentSession {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let unauthenticated =
            || ApiError::unauthenticated("unauthenticated", "a valid session is required");
        let token = state
            .sessions
            .cookie
            .read(&parts.headers)
            .ok_or_else(unauthenticated)?;
        authenticate_session(&state.db, &state.sessions, token)
            .await
            .map_err(ApiError::internal)?
            .map(Self)
            .ok_or_else(unauthenticated)
    }
}

impl OptionalFromRequestParts<AppState> for CurrentSession {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Option<Self>, ApiError> {
        let Some(token) = state.sessions.cookie.read(&parts.headers) else {
            return Ok(None);
        };
        authenticate_session(&state.db, &state.sessions, token)
            .await
            .map_err(ApiError::internal)
            .map(|session| session.map(Self))
    }
}

pub(crate) struct CsrfProtectedSession(pub(crate) AuthenticatedSession);

impl FromRequestParts<AppState> for CsrfProtectedSession {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let CurrentSession(session) =
            <CurrentSession as FromRequestParts<AppState>>::from_request_parts(parts, state)
                .await?;
        let verified = parts
            .headers
            .get(CSRF_TOKEN_HEADER)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|candidate| session.token.verify_csrf_token(candidate));
        if !verified {
            return Err(ApiError::forbidden(
                "csrf_token_invalid",
                "the X-CSRF-Token header is missing or invalid",
            ));
        }
        Ok(Self(session))
    }
}
