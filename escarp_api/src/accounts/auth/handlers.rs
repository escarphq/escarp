// SPDX-License-Identifier: AGPL-3.0-only

use std::{net::SocketAddr, sync::Arc, time::Duration};

use axum::{
    Json, Router,
    extract::{ConnectInfo, State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode},
    routing::post,
};
use serde::{Deserialize, Serialize};

use sqlx::PgPool;
use tokio::sync::Notify;

use super::{
    password::{PasswordHasher, PasswordHashingError},
    registration::{RegisterUserError, Registration, RegistrationError, register_user},
    resend_queue::{ResendQueue, ResendRequest},
};
use crate::{
    accounts::{
        ConfirmEmailVerificationError, EmailAddress, EmailVerificationLimits,
        EmailVerificationToken, Username, UsernameError, VerificationEmailSettings,
        confirm_email_verification, run_verification_email_delivery,
    },
    client_ip::TrustedProxies,
    config::{EmailVerificationConfig, RegistrationConfig},
    error::ApiError,
    mail::Mailer,
    rate_limit::RateLimiter,
    state::AppState,
};

const RESEND_RETRY_AFTER: Duration = Duration::from_secs(5);

pub(crate) struct AuthState {
    password_hasher: PasswordHasher,
    registration_limiter: RateLimiter,
    verification_limiter: RateLimiter,
    reservation_period: Duration,
    hashing_retry_after: Duration,
    resend_queue: ResendQueue,
    delivery_wake: Option<Arc<Notify>>,
}

impl AuthState {
    pub(crate) fn new(
        db: &PgPool,
        registration: &RegistrationConfig,
        email_verification: &EmailVerificationConfig,
        mailer: Option<Mailer>,
    ) -> Self {
        let delivery_wake = mailer
            .zip(email_verification.recipient_hash_key.clone())
            .map(|(mailer, recipient_hash_key)| {
                let settings = VerificationEmailSettings {
                    public_app_url: email_verification.public_app_url.clone(),
                    limits: EmailVerificationLimits {
                        per_recipient: email_verification.recipient_limit,
                        per_account: email_verification.account_limit,
                        window: email_verification.limit_window,
                    },
                    recipient_hash_key,
                    token_validity: registration.reservation_period,
                };
                let wake = Arc::new(Notify::new());
                tokio::spawn(run_verification_email_delivery(
                    db.clone(),
                    mailer,
                    settings,
                    Arc::clone(&wake),
                ));
                wake
            });
        let resend_queue = ResendQueue::start(
            db.clone(),
            delivery_wake.clone(),
            email_verification.resend_queue_capacity,
        );

        Self {
            password_hasher: PasswordHasher::new(
                registration.password_hashing_concurrency,
                registration.password_hashing_queue_limit,
                registration.password_hashing_max_wait,
            ),
            hashing_retry_after: registration.password_hashing_max_wait,
            registration_limiter: RateLimiter::new(
                registration.rate_limit_requests,
                registration.rate_limit_window,
            ),
            verification_limiter: RateLimiter::new(
                email_verification.rate_limit_requests,
                email_verification.limit_window,
            ),
            reservation_period: registration.reservation_period,
            resend_queue,
            delivery_wake,
        }
    }

    fn wake_verification_email_delivery(&self) {
        if let Some(wake) = &self.delivery_wake {
            wake.notify_one();
        }
    }
}

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/auth/register", post(register))
        .route(
            "/api/v1/auth/email-verification/confirm",
            post(confirm_email),
        )
        .route(
            "/api/v1/auth/email-verification/resend",
            post(resend_verification_email),
        )
}

fn record_client_request(
    limiter: &RateLimiter,
    trusted_proxies: &TrustedProxies,
    peer: SocketAddr,
    headers: &HeaderMap,
) -> Result<(), ApiError> {
    let client_ip = trusted_proxies.resolve_client_ip(peer.ip(), headers);
    limiter
        .record_request(client_ip)
        .map_err(|limited| ApiError::RateLimited {
            retry_after: limited.retry_after,
        })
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
    record_client_request(
        &state.auth.registration_limiter,
        &state.trusted_proxies,
        peer,
        &headers,
    )?;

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

    let id = register_user(
        &state.db,
        &state.auth.password_hasher,
        registration,
        state.auth.reservation_period,
    )
    .await
    .map_err(|error| match error {
        RegisterUserError::UsernameTaken => {
            ApiError::conflict("username_taken", "username is already taken")
        }
        RegisterUserError::PasswordHashing(PasswordHashingError::Busy) => ApiError::ServiceBusy {
            retry_after: state.auth.hashing_retry_after,
        },
        error => ApiError::internal(error),
    })?;
    tracing::info!(identity_id = %id.as_uuid(), "user registered");
    state.auth.wake_verification_email_delivery();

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

#[derive(Deserialize)]
struct ConfirmEmailRequest {
    token: String,
}

#[derive(Serialize)]
struct StatusResponse {
    status: &'static str,
}

async fn confirm_email(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<ConfirmEmailRequest>, JsonRejection>,
) -> Result<Json<StatusResponse>, ApiError> {
    record_client_request(
        &state.auth.verification_limiter,
        &state.trusted_proxies,
        peer,
        &headers,
    )?;
    let Json(request) = body.map_err(|_| {
        ApiError::invalid_request(
            "invalid_request_body",
            "request body must be a JSON object with a token",
        )
    })?;
    let invalid_token = || {
        ApiError::invalid_request(
            "invalid_token",
            "the verification token is invalid or expired",
        )
    };
    let token = EmailVerificationToken::parse(&request.token).ok_or_else(invalid_token)?;

    let id = confirm_email_verification(&state.db, token.as_str())
        .await
        .map_err(|error| match error {
            ConfirmEmailVerificationError::InvalidToken => invalid_token(),
            ConfirmEmailVerificationError::EmailAddressTaken => ApiError::conflict(
                "email_address_taken",
                "the email address is already verified by another account",
            ),
            ConfirmEmailVerificationError::Database(error) => ApiError::internal(error),
        })?;
    tracing::info!(identity_id = %id.as_uuid(), "email address verified");

    Ok(Json(StatusResponse { status: "verified" }))
}

#[derive(Deserialize)]
struct ResendVerificationRequest {
    username: String,
    email: String,
}

// The response never depends on whether a matching pending registration
// exists or whether delivery limits suppress the email. A full queue is a
// global condition and is reported as such.
async fn resend_verification_email(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<ResendVerificationRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<StatusResponse>), ApiError> {
    record_client_request(
        &state.auth.verification_limiter,
        &state.trusted_proxies,
        peer,
        &headers,
    )?;
    let Json(request) = body.map_err(|_| {
        ApiError::invalid_request(
            "invalid_request_body",
            "request body must be a JSON object with username and email",
        )
    })?;
    let username = Username::parse(&request.username)
        .map_err(|error| ApiError::invalid_request("invalid_username", error))?;
    let email = EmailAddress::parse(&request.email)
        .map_err(|error| ApiError::invalid_request("invalid_email", error))?;

    state
        .auth
        .resend_queue
        .enqueue(ResendRequest { username, email })
        .map_err(|_| ApiError::ServiceBusy {
            retry_after: RESEND_RETRY_AFTER,
        })?;

    Ok((
        StatusCode::ACCEPTED,
        Json(StatusResponse { status: "accepted" }),
    ))
}
