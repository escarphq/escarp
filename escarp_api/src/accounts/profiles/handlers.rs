// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Json, Router,
    extract::{Path, State, rejection::JsonRejection},
    response::Response,
    routing::get,
};
use serde::{Deserialize, Serialize};

use super::{
    Biography, DisplayName,
    models::{OwnProfile, PublicUser},
    repository::{find_own_profile, find_public_user, update_profile},
};
use crate::{
    accounts::{
        CsrfProtectedSession, CurrentSession, IdentityKind, Username,
        badges::{PublicBadge, list_held_badges},
        private_json,
    },
    error::ApiError,
    state::AppState,
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/account/profile",
            get(show_own_profile).patch(edit_own_profile),
        )
        .route("/api/v1/users/{username}", get(show_public_user))
}

#[derive(Serialize)]
struct OwnProfileResponse {
    profile: OwnProfile,
}

fn missing_account() -> ApiError {
    ApiError::unauthenticated("unauthenticated", "a valid session is required")
}

async fn show_own_profile(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
) -> Result<Response, ApiError> {
    let profile = find_own_profile(&state.db, session.user_id)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(missing_account)?;
    Ok(private_json(OwnProfileResponse { profile }))
}

#[derive(Deserialize)]
struct ProfileUpdateRequest {
    display_name: Option<String>,
    biography: Option<String>,
}

async fn edit_own_profile(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    body: Result<Json<ProfileUpdateRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    state.auth.record_account_update(session.user_id)?;
    let invalid_body = || {
        ApiError::invalid_request(
            "invalid_request_body",
            "request body must be a JSON object with display_name or biography",
        )
    };
    let Json(request) = body.map_err(|_| invalid_body())?;
    if request.display_name.is_none() && request.biography.is_none() {
        return Err(invalid_body());
    }
    let display_name = request
        .display_name
        .as_deref()
        .map(DisplayName::parse)
        .transpose()
        .map_err(|error| ApiError::invalid_request("invalid_display_name", error))?;
    let biography = request
        .biography
        .as_deref()
        .map(Biography::parse)
        .transpose()
        .map_err(|error| ApiError::invalid_request("invalid_biography", error))?;

    let profile = update_profile(
        &state.db,
        session.user_id,
        display_name.as_ref(),
        biography.as_ref(),
    )
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(missing_account)?;
    tracing::info!(identity_id = %session.user_id.as_uuid(), "profile updated");
    Ok(private_json(OwnProfileResponse { profile }))
}

#[derive(Serialize)]
struct PublicUserResponse {
    user: PublicUser,
}

async fn show_public_user(
    State(state): State<AppState>,
    Path(username): Path<String>,
) -> Result<Json<PublicUserResponse>, ApiError> {
    let username = Username::parse(&username).map_err(|_| ApiError::NotFound)?;
    let row = find_public_user(&state.db, &username)
        .await
        .map_err(ApiError::internal)?
        .ok_or(ApiError::NotFound)?;
    let kind = IdentityKind::parse(&row.kind).ok_or(ApiError::NotFound)?;
    let badges = list_held_badges(&state.db, row.id, kind)
        .await
        .map_err(ApiError::internal)?;

    Ok(Json(PublicUserResponse {
        user: PublicUser {
            id: row.id,
            username: row.username,
            display_name: row.display_name,
            biography: row.biography,
            registered_at: row.registered_at,
            badges: badges.iter().map(PublicBadge::from).collect(),
        },
    }))
}
