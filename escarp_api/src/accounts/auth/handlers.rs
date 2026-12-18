// SPDX-License-Identifier: AGPL-3.0-only

use std::{net::SocketAddr, time::Duration};

use axum::{
    Json, Router,
    extract::{ConnectInfo, State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode},
    routing::post,
};
use serde::{Deserialize, Serialize};

use super::{
    password::{PasswordHasher, PasswordHashingError},
    registration::{
        RegisterUserError, Registration, RegistrationError, RegistrationOutcome, register_user,
    },
};
use crate::{
    accounts::UsernameError, config::RegistrationConfig, error::ApiError, rate_limit::RateLimiter,
    state::AppState,
};

/// Shared state of the authentication endpoints.
pub(crate) struct AuthState {
    password_hasher: PasswordHasher,
    registration_limiter: RateLimiter,
    reservation_period: Duration,
    hashing_retry_after: Duration,
}

impl AuthState {
    pub(crate) fn new(config: &RegistrationConfig) -> Self {
        Self {
            password_hasher: PasswordHasher::new(
                config.password_hashing_concurrency,
                config.password_hashing_queue_limit,
                config.password_hashing_max_wait,
            ),
            hashing_retry_after: config.password_hashing_max_wait,
            registration_limiter: RateLimiter::new(
                config.rate_limit_requests,
                config.rate_limit_window,
            ),
            reservation_period: config.reservation_period,
        }
    }
}

pub(crate) fn routes() -> Router<AppState> {
    Router::new().route("/api/v1/auth/register", post(register))
}

#[derive(Deserialize)]
struct RegisterRequest {
    username: String,
    display_name: Option<String>,
    email: String,
    password: String,
}

#[derive(Serialize)]
struct RegisterResponse {
    status: &'static str,
}

async fn register(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<RegisterRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<RegisterResponse>), ApiError> {
    let client_ip = state.trusted_proxies.resolve_client_ip(peer.ip(), &headers);
    state
        .auth
        .registration_limiter
        .record_request(client_ip)
        .map_err(|limited| ApiError::RateLimited {
            retry_after: limited.retry_after,
        })?;

    let Json(request) = body.map_err(|_| {
        ApiError::invalid_request(
            "invalid_request_body",
            "request body must be a JSON object with username, email and password",
        )
    })?;
    let registration = Registration::parse(
        &request.username,
        request.display_name.as_deref(),
        &request.email,
        request.password,
    )
    .map_err(reject_registration)?;

    let outcome = register_user(
        &state.db,
        &state.auth.password_hasher,
        registration,
        state.auth.reservation_period,
    )
    .await;
    match outcome {
        Ok(RegistrationOutcome::Registered(id)) => {
            tracing::info!(identity_id = %id.as_uuid(), "user registered");
        }
        Ok(RegistrationOutcome::EmailAlreadyRegistered) => {
            tracing::info!("registration ignored for an already registered email address");
        }
        Err(RegisterUserError::UsernameTaken) => {
            return Err(ApiError::conflict(
                "username_taken",
                "username is already taken",
            ));
        }
        Err(RegisterUserError::PasswordHashing(PasswordHashingError::Busy)) => {
            return Err(ApiError::ServiceBusy {
                retry_after: state.auth.hashing_retry_after,
            });
        }
        Err(error) => return Err(ApiError::internal(error)),
    }

    // Both outcomes share one response so that registered email addresses
    // cannot be discovered through this endpoint.
    Ok((
        StatusCode::ACCEPTED,
        Json(RegisterResponse {
            status: "pending_verification",
        }),
    ))
}

fn reject_registration(error: RegistrationError) -> ApiError {
    let code = match error {
        RegistrationError::Username(UsernameError::Reserved) => "username_reserved",
        RegistrationError::Username(_) => "invalid_username",
        RegistrationError::DisplayName(_) => "invalid_display_name",
        RegistrationError::Email(_) => "invalid_email",
        RegistrationError::Password(_) => "invalid_password",
    };
    ApiError::invalid_request(code, error)
}
