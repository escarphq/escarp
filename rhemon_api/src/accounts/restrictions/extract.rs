// SPDX-License-Identifier: AGPL-3.0-only

use axum::{extract::FromRequestParts, http::request::Parts};

use super::enforcement::reject_active_restriction;
use crate::{
    accounts::sessions::{AuthenticatedSession, CsrfProtectedSession},
    error::ApiError,
    state::AppState,
};

pub(crate) struct ContributorSession(pub(crate) AuthenticatedSession);

impl FromRequestParts<AppState> for ContributorSession {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let CsrfProtectedSession(session) =
            CsrfProtectedSession::from_request_parts(parts, state).await?;
        reject_active_restriction(&state.db, session.user_id).await?;
        Ok(Self(session))
    }
}
