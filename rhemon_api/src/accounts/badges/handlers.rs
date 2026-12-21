// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Json, Router,
    extract::{State, rejection::JsonRejection},
    response::Response,
    routing::{get, put},
};
use serde::{Deserialize, Serialize};

use super::{
    models::{HeldBadge, OwnBadge},
    service::{FeatureBadgesError, MAX_FEATURED_BADGES, feature_badges, list_held_badges},
};
use crate::{
    accounts::{ContributorSession, CurrentSession, IdentityKind, private_json},
    error::ApiError,
    state::AppState,
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/account/badges", get(show_own_badges))
        .route(
            "/api/v1/account/badges/featured",
            put(update_featured_badges),
        )
}

#[derive(Serialize)]
struct OwnBadgesResponse {
    badges: Vec<OwnBadge>,
    featured_limit: usize,
}

fn own_badges_response(held: Vec<HeldBadge>) -> Response {
    private_json(OwnBadgesResponse {
        badges: held.into_iter().map(OwnBadge::from).collect(),
        featured_limit: MAX_FEATURED_BADGES,
    })
}

async fn show_own_badges(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
) -> Result<Response, ApiError> {
    let held = list_held_badges(&state.db, session.user_id, IdentityKind::User)
        .await
        .map_err(ApiError::internal)?;
    Ok(own_badges_response(held))
}

#[derive(Deserialize)]
struct FeaturedBadgesRequest {
    badges: Vec<String>,
}

async fn update_featured_badges(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    body: Result<Json<FeaturedBadgesRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    state.auth.record_account_update(session.user_id)?;
    let Json(request) = body.map_err(|_| {
        ApiError::invalid_request(
            "invalid_request_body",
            "request body must be a JSON object with a badges array",
        )
    })?;
    let held = feature_badges(&state.db, session.user_id, &request.badges)
        .await
        .map_err(|error| match error {
            FeatureBadgesError::TooMany
            | FeatureBadgesError::Duplicate
            | FeatureBadgesError::NotSelectable => {
                ApiError::invalid_request("invalid_featured_badges", error)
            }
            FeatureBadgesError::UnknownIdentity => {
                ApiError::unauthenticated("unauthenticated", "a valid session is required")
            }
            FeatureBadgesError::AccountRestricted(restricted) => restricted.into(),
            FeatureBadgesError::Database(error) => ApiError::internal(error),
        })?;
    tracing::info!(identity_id = %session.user_id.as_uuid(), "featured badges updated");
    Ok(own_badges_response(held))
}
