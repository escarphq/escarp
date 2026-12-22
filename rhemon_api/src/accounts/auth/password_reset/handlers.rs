// SPDX-License-Identifier: AGPL-3.0-only

use std::{net::SocketAddr, sync::Arc, time::Duration};

use axum::{
    Json, Router,
    extract::{ConnectInfo, State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode},
    routing::post,
};
use serde::Deserialize;
use sqlx::PgPool;
use tokio::sync::Notify;

use super::{
    delivery::run_password_reset_email_delivery,
    service::{
        PasswordResetEmailSettings, PasswordResetToken, ResetPasswordError, request_password_reset,
        reset_password,
    },
};
use crate::{
    accounts::{
        EmailAddress, Password, PasswordHashingError,
        auth::{
            email_request_queue::EmailRequestQueue,
            handlers::{StatusResponse, record_client_request},
        },
    },
    background_tasks::BackgroundTasks,
    config::EmailVerificationConfig,
    error::ApiError,
    mail::Mailer,
    rate_limit::RateLimiter,
    state::AppState,
};

const REQUEST_RETRY_AFTER: Duration = Duration::from_secs(5);

pub(in crate::accounts::auth) struct PasswordResetState {
    request_limiter: RateLimiter,
    confirmation_limiter: RateLimiter,
    requests: EmailRequestQueue<EmailAddress>,
}

impl PasswordResetState {
    pub(in crate::accounts::auth) fn new(
        db: &PgPool,
        config: &EmailVerificationConfig,
        mailer: Option<Mailer>,
        tasks: &BackgroundTasks,
    ) -> Self {
        let delivery_wake =
            mailer
                .zip(config.recipient_hash_key.clone())
                .map(|(mailer, recipient_hash_key)| {
                    let settings = PasswordResetEmailSettings {
                        public_app_url: config.public_app_url.clone(),
                        recipient_limit: config.recipient_limit,
                        limit_window: config.limit_window,
                        recipient_hash_key,
                    };
                    let wake = Arc::new(Notify::new());
                    tasks.spawn(
                        "password reset email delivery",
                        run_password_reset_email_delivery(
                            db.clone(),
                            mailer,
                            settings,
                            Arc::clone(&wake),
                        ),
                    );
                    wake
                });
        let pool = db.clone();
        let requests = EmailRequestQueue::start(
            tasks,
            "password reset email requests",
            config.resend_queue_capacity,
            delivery_wake,
            move |email: EmailAddress| {
                let pool = pool.clone();
                async move { request_password_reset(&pool, &email).await }
            },
        );
        Self {
            request_limiter: RateLimiter::new(config.rate_limit_requests, config.limit_window),
            confirmation_limiter: RateLimiter::new(config.rate_limit_requests, config.limit_window),
            requests,
        }
    }
}

pub(in crate::accounts::auth) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/auth/password-reset/request", post(request_reset))
        .route("/api/v1/auth/password-reset/confirm", post(confirm_reset))
}

#[derive(Deserialize)]
struct PasswordResetRequest {
    email: String,
}

async fn request_reset(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<PasswordResetRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<StatusResponse>), ApiError> {
    let password_reset = &state.auth.password_reset;
    record_client_request(
        &password_reset.request_limiter,
        &state.trusted_proxies,
        peer,
        &headers,
    )?;
    let Json(request) = body.map_err(|_| {
        ApiError::invalid_request(
            "invalid_request_body",
            "request body must be a JSON object with an email",
        )
    })?;
    let email = EmailAddress::parse(&request.email)
        .map_err(|error| ApiError::invalid_request("invalid_email", error))?;

    password_reset
        .requests
        .enqueue(email)
        .map_err(|_| ApiError::ServiceBusy {
            retry_after: REQUEST_RETRY_AFTER,
        })?;
    Ok((
        StatusCode::ACCEPTED,
        Json(StatusResponse { status: "accepted" }),
    ))
}

#[derive(Deserialize)]
struct PasswordResetConfirmation {
    token: String,
    new_password: String,
}

async fn confirm_reset(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<PasswordResetConfirmation>, JsonRejection>,
) -> Result<Json<StatusResponse>, ApiError> {
    record_client_request(
        &state.auth.password_reset.confirmation_limiter,
        &state.trusted_proxies,
        peer,
        &headers,
    )?;
    let Json(confirmation) = body.map_err(|_| {
        ApiError::invalid_request(
            "invalid_request_body",
            "request body must be a JSON object with token and new_password",
        )
    })?;
    let token = PasswordResetToken::parse(&confirmation.token).ok_or_else(|| {
        ApiError::invalid_request("invalid_token", ResetPasswordError::InvalidToken)
    })?;
    let new_password = Password::parse(confirmation.new_password)
        .map_err(|error| ApiError::invalid_request("invalid_password", error))?;

    let user_id = reset_password(&state.db, &state.auth.password_hasher, &token, new_password)
        .await
        .map_err(|error| match error {
            ResetPasswordError::InvalidToken => ApiError::invalid_request("invalid_token", error),
            ResetPasswordError::PasswordHashing(PasswordHashingError::Busy) => {
                ApiError::ServiceBusy {
                    retry_after: state.auth.hashing_retry_after,
                }
            }
            error => ApiError::internal(error),
        })?;
    tracing::info!(identity_id = %user_id.as_uuid(), "password reset");

    Ok(Json(StatusResponse {
        status: "password_reset",
    }))
}
