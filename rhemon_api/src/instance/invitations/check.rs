// SPDX-License-Identifier: AGPL-3.0-only

use std::{net::SocketAddr, time::Duration};

use axum::{
    Json, Router,
    extract::{ConnectInfo, State, rejection::JsonRejection},
    http::HeaderMap,
    response::Response,
    routing::post,
};
use serde::{Deserialize, Serialize};

use super::{PresentedInvitation, UsableInvitation, find_usable_invitation};
use crate::{
    accounts::{private_json, record_client_request},
    error::ApiError,
    rate_limit::RateLimiter,
    state::AppState,
};

const CHECK_LIMIT: u32 = 20;
const CHECK_LIMIT_WINDOW: Duration = Duration::from_secs(10 * 60);

pub(crate) struct InvitationChecks {
    limiter: RateLimiter,
}

impl Default for InvitationChecks {
    fn default() -> Self {
        Self {
            limiter: RateLimiter::new(CHECK_LIMIT, CHECK_LIMIT_WINDOW),
        }
    }
}

#[derive(Deserialize)]
struct CheckInvitationRequest {
    code: String,
}

#[derive(Serialize)]
struct CheckInvitationResponse {
    kind: String,
    expires_at: Option<String>,
}

pub(crate) fn routes() -> Router<AppState> {
    Router::new().route("/api/v1/invitations/check", post(check_invitation))
}

async fn check_invitation(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<CheckInvitationRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    record_client_request(
        &state.invitation_checks.limiter,
        &state.trusted_proxies,
        peer,
        &headers,
    )?;
    let Json(request) = body.map_err(|_| {
        ApiError::invalid_request(
            "invalid_request_body",
            "request body must be a JSON object with a code",
        )
    })?;

    let presented = PresentedInvitation::from_input(&request.code);
    let UsableInvitation {
        kind, expires_at, ..
    } = find_usable_invitation(&state.db, &presented).await?;
    Ok(private_json(CheckInvitationResponse { kind, expires_at }))
}
