// SPDX-License-Identifier: AGPL-3.0-only

use std::{net::SocketAddr, sync::Arc, time::Duration};

use axum::{
    Json, Router,
    extract::{ConnectInfo, State, rejection::JsonRejection},
    http::{
        HeaderMap, StatusCode,
        header::{SET_COOKIE, USER_AGENT},
    },
    response::{IntoResponse, Response},
    routing::post,
};
use serde::{Deserialize, Serialize};

use sqlx::PgPool;
use tokio::sync::Notify;

use super::{
    email_request_queue::EmailRequestQueue,
    login::{LogInError, VerifiedLogin, login_attempt_key, verify_login},
    origin::AllowedOrigin,
    password::{PasswordHasher, PasswordHashingError},
    password_change::{
        ChangePasswordError, ConfirmPasswordError, PasswordChange, change_password,
        confirm_password,
    },
    password_reset::{self, PasswordResetState},
    registration::{RegisterUserError, Registration, RegistrationError, register_user},
};
use crate::{
    accounts::{
        ConfirmEmailVerificationError, CsrfProtectedSession, EmailAddress, EmailVerificationLimits,
        EmailVerificationToken, IdentityId, Username, UsernameError, VerificationEmailSettings,
        confirm_email_verification, request_verification_email, run_verification_email_delivery,
        sessions::{SessionView, StartSessionError, StartedSession, private_json, start_session},
        users::{Account, find_account},
    },
    background_tasks::BackgroundTasks,
    client_ip::TrustedProxies,
    config::{EmailVerificationConfig, RegistrationConfig, SessionConfig},
    error::ApiError,
    instance::is_admitted,
    mail::Mailer,
    rate_limit::RateLimiter,
    state::AppState,
};

const RESEND_RETRY_AFTER: Duration = Duration::from_secs(5);
const PASSWORD_CHANGE_LIMIT: u32 = 5;
const PASSWORD_CHANGE_LIMIT_WINDOW: Duration = Duration::from_secs(15 * 60);
const ACCOUNT_UPDATE_LIMIT: u32 = 30;
const ACCOUNT_UPDATE_LIMIT_WINDOW: Duration = Duration::from_secs(10 * 60);

struct ResendRequest {
    username: Username,
    email: EmailAddress,
}

pub(crate) struct AuthState {
    pub(super) password_hasher: PasswordHasher,
    pub(super) password_reset: PasswordResetState,
    registration_limiter: RateLimiter,
    verification_limiter: RateLimiter,
    login_limiter: RateLimiter,
    login_identifier_limiter: RateLimiter<[u8; 32]>,
    password_change_limiter: RateLimiter<IdentityId>,
    account_update_limiter: RateLimiter<IdentityId>,
    login_origin: AllowedOrigin,
    reservation_period: Duration,
    pub(super) hashing_retry_after: Duration,
    resend_queue: EmailRequestQueue<ResendRequest>,
    delivery_wake: Option<Arc<Notify>>,
}

impl AuthState {
    pub(crate) fn new(
        db: &PgPool,
        registration: &RegistrationConfig,
        email_verification: &EmailVerificationConfig,
        sessions: &SessionConfig,
        mailer: Option<Mailer>,
        tasks: &BackgroundTasks,
    ) -> Self {
        let password_reset = PasswordResetState::new(db, email_verification, mailer.clone(), tasks);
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
                tasks.spawn(
                    "verification email delivery",
                    run_verification_email_delivery(
                        db.clone(),
                        mailer,
                        settings,
                        Arc::clone(&wake),
                    ),
                );
                wake
            });
        let pool = db.clone();
        let resend_queue = EmailRequestQueue::start(
            tasks,
            "verification email requests",
            email_verification.resend_queue_capacity,
            delivery_wake.clone(),
            move |ResendRequest { username, email }| {
                let pool = pool.clone();
                async move { request_verification_email(&pool, &username, &email).await }
            },
        );

        Self {
            password_hasher: PasswordHasher::new(
                registration.password_hashing_concurrency,
                registration.password_hashing_queue_limit,
                registration.password_hashing_max_wait,
            ),
            password_reset,
            hashing_retry_after: registration.password_hashing_max_wait,
            registration_limiter: RateLimiter::new(
                registration.rate_limit_requests,
                registration.rate_limit_window,
            ),
            verification_limiter: RateLimiter::new(
                email_verification.rate_limit_requests,
                email_verification.limit_window,
            ),
            login_limiter: RateLimiter::new(
                sessions.login_rate_limit_requests,
                sessions.login_rate_limit_window,
            ),
            login_identifier_limiter: RateLimiter::new(
                sessions.login_identifier_limit,
                sessions.login_identifier_limit_window,
            )
            .admitting_untracked_keys_when_full(),
            password_change_limiter: RateLimiter::new(
                PASSWORD_CHANGE_LIMIT,
                PASSWORD_CHANGE_LIMIT_WINDOW,
            ),
            account_update_limiter: RateLimiter::new(
                ACCOUNT_UPDATE_LIMIT,
                ACCOUNT_UPDATE_LIMIT_WINDOW,
            ),
            login_origin: AllowedOrigin::of_url(&email_verification.public_app_url),
            reservation_period: registration.reservation_period,
            resend_queue,
            delivery_wake,
        }
    }

    pub(crate) fn record_account_update(&self, user_id: IdentityId) -> Result<(), ApiError> {
        record_identity_request(&self.account_update_limiter, user_id)
    }

    pub(crate) async fn confirm_password(
        &self,
        pool: &PgPool,
        identity: IdentityId,
        password: String,
    ) -> Result<String, ApiError> {
        record_identity_request(&self.password_change_limiter, identity)?;
        confirm_password(pool, &self.password_hasher, identity, password)
            .await
            .map_err(|error| match error {
                ConfirmPasswordError::IncorrectPassword => {
                    ApiError::invalid_request("incorrect_password", error)
                }
                ConfirmPasswordError::PasswordHashing(PasswordHashingError::Busy) => {
                    ApiError::ServiceBusy {
                        retry_after: self.hashing_retry_after,
                    }
                }
                error => ApiError::internal(error),
            })
    }

    pub(crate) fn delivers_email(&self) -> bool {
        self.delivery_wake.is_some()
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
        .route("/api/v1/auth/login", post(log_in))
        .route("/api/v1/account/password", post(update_password))
        .merge(password_reset::routes())
}

fn record_identity_request(
    limiter: &RateLimiter<IdentityId>,
    user_id: IdentityId,
) -> Result<(), ApiError> {
    limiter
        .record_key(user_id)
        .map_err(|limited| ApiError::RateLimited {
            retry_after: limited.retry_after,
        })
}

pub(crate) fn record_client_request(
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
    invitation_code: Option<String>,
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
    let registration = match &request.invitation_code {
        Some(code) => registration.with_invitation_code(code),
        None => registration,
    };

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
        RegisterUserError::Rejected(rejection) => rejection.into(),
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
pub(super) struct StatusResponse {
    pub(super) status: &'static str,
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

#[derive(Deserialize)]
struct LoginRequest {
    identifier: String,
    password: String,
}

#[derive(Serialize)]
struct LoginResponse {
    account: Account,
    session: SessionView,
    csrf_token: String,
    admitted: bool,
}

async fn log_in(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<LoginRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    if !state.auth.login_origin.permits(&headers) {
        return Err(ApiError::forbidden(
            "origin_not_allowed",
            "requests from this origin are not allowed",
        ));
    }
    record_client_request(
        &state.auth.login_limiter,
        &state.trusted_proxies,
        peer,
        &headers,
    )?;
    let Json(request) = body.map_err(|_| {
        ApiError::invalid_request(
            "invalid_request_body",
            "request body must be a JSON object with identifier and password",
        )
    })?;
    state
        .auth
        .login_identifier_limiter
        .record_key(login_attempt_key(&request.identifier))
        .map_err(|limited| ApiError::RateLimited {
            retry_after: limited.retry_after,
        })?;

    let VerifiedLogin {
        user_id,
        password_hash,
    } = verify_login(
        &state.db,
        &state.auth.password_hasher,
        &request.identifier,
        request.password,
    )
    .await
    .map_err(|error| match error {
        LogInError::InvalidCredentials => ApiError::unauthenticated("invalid_credentials", error),
        LogInError::EmailNotVerified => ApiError::forbidden("email_not_verified", error),
        LogInError::PasswordHashing(PasswordHashingError::Busy) => ApiError::ServiceBusy {
            retry_after: state.auth.hashing_retry_after,
        },
        error => ApiError::internal(error),
    })?;

    let user_agent = headers
        .get(USER_AGENT)
        .and_then(|value| value.to_str().ok());
    let replaced = state.sessions.cookie.read(&headers);
    let StartedSession { token, summary } = start_session(
        &state.db,
        &state.sessions,
        user_id,
        &password_hash,
        user_agent,
        replaced.as_ref(),
    )
    .await
    .map_err(|error| match error {
        StartSessionError::StaleCredential => {
            ApiError::unauthenticated("invalid_credentials", LogInError::InvalidCredentials)
        }
        error => ApiError::internal(error),
    })?;
    let account = find_account(&state.db, user_id)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| {
            ApiError::unauthenticated("invalid_credentials", LogInError::InvalidCredentials)
        })?;
    let admitted = is_admitted(&state.db, user_id)
        .await
        .map_err(ApiError::internal)?;
    tracing::info!(identity_id = %user_id.as_uuid(), "session started");

    let cookie = state.sessions.cookie.issue(&token, state.sessions.lifetime);
    let body = LoginResponse {
        account,
        session: SessionView {
            summary,
            current: true,
        },
        csrf_token: token.csrf_token(),
        admitted,
    };
    Ok(([(SET_COOKIE, cookie)], private_json(body)).into_response())
}

#[derive(Deserialize)]
struct PasswordChangeRequest {
    current_password: String,
    new_password: String,
    #[serde(default)]
    revoke_bot_tokens: bool,
}

#[derive(Serialize)]
struct PasswordChangeResponse {
    revoked_sessions: u64,
    revoked_bot_tokens: u64,
}

async fn update_password(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    body: Result<Json<PasswordChangeRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    record_identity_request(&state.auth.password_change_limiter, session.user_id)?;
    let Json(request) = body.map_err(|_| {
        ApiError::invalid_request(
            "invalid_request_body",
            "request body must be a JSON object with current_password and new_password",
        )
    })?;

    let outcome = change_password(
        &state.db,
        &state.auth.password_hasher,
        &session,
        PasswordChange {
            current_password: request.current_password,
            new_password: request.new_password,
            revoke_bot_tokens: request.revoke_bot_tokens,
        },
    )
    .await
    .map_err(|error| match error {
        ChangePasswordError::IncorrectPassword => {
            ApiError::invalid_request("incorrect_password", error)
        }
        ChangePasswordError::Unchanged => ApiError::invalid_request("password_unchanged", error),
        ChangePasswordError::InvalidPassword(_) => {
            ApiError::invalid_request("invalid_password", error)
        }
        ChangePasswordError::ConcurrentChange => ApiError::conflict("password_changed", error),
        ChangePasswordError::PasswordHashing(PasswordHashingError::Busy) => ApiError::ServiceBusy {
            retry_after: state.auth.hashing_retry_after,
        },
        error => ApiError::internal(error),
    })?;
    tracing::info!(
        identity_id = %session.user_id.as_uuid(),
        revoked = outcome.revoked_sessions,
        revoked_bot_tokens = outcome.revoked_bot_tokens,
        "password changed"
    );
    Ok(private_json(PasswordChangeResponse {
        revoked_sessions: outcome.revoked_sessions,
        revoked_bot_tokens: outcome.revoked_bot_tokens,
    }))
}
