// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Extension, Json, Router,
    extract::{
        Path, Query, State,
        rejection::{JsonRejection, QueryRejection},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use std::time::Duration;

use serde::{Deserialize, Deserializer, Serialize};
use uuid::Uuid;

use super::{
    BotCapability, BotPrincipal, BotPublicationError, BotState,
    models::{Bot, BotCapabilityRequest, BotListFilter, BotToken},
    moderation,
    routes::INTROSPECTION_ROUTE,
    service::{self, BotError},
    settings::{BotRequestLimits, BotWriteBusy},
    validation::{
        BotChanges, BotDetails, BotInputError, NewBot, NewToken, parse_capability,
        parse_decision_note, parse_disable_reason, parse_request_reason,
    },
};
use crate::{
    accounts::{
        ContributorSession, CsrfProtectedSession, CurrentSession, IdentityId, UsernameError,
        private_json,
    },
    error::ApiError,
    moderation::{PageRequest, read_moderation_body, read_query},
    state::AppState,
};

const INVALID_BOT: &str = "invalid_bot";
const BOT_WRITE_RETRY_AFTER: Duration = Duration::from_secs(5);

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/bots", get(list_bots).post(create_bot))
        .route("/api/v1/account/bots", get(show_own_bots))
        .route("/api/v1/bots/{bot_id}", get(show_bot).patch(update_bot))
        .route(
            "/api/v1/bots/{bot_id}/pause",
            put(pause_bot).delete(resume_bot),
        )
        .route("/api/v1/bots/{bot_id}/retire", post(retire_bot))
        .route("/api/v1/bots/{bot_id}/rules", put(accept_rules))
        .route(
            "/api/v1/bots/{bot_id}/tokens",
            get(show_tokens)
                .post(create_token)
                .delete(revoke_all_tokens),
        )
        .route(
            "/api/v1/bots/{bot_id}/tokens/{token_id}",
            axum::routing::delete(revoke_token),
        )
        .route(
            "/api/v1/bots/{bot_id}/capability-requests",
            post(request_capability),
        )
        .route(
            "/api/v1/bots/{bot_id}/grants/{capability}",
            put(grant_capability).delete(revoke_capability),
        )
        .route(
            "/api/v1/bots/{bot_id}/capability-requests/{request_id}/decline",
            post(decline_request),
        )
        .route("/api/v1/bots/{bot_id}/disable", post(disable_bot))
        .route("/api/v1/bots/{bot_id}/enable", post(enable_bot))
        .route(INTROSPECTION_ROUTE, get(show_principal))
}

impl From<BotPublicationError> for ApiError {
    fn from(error: BotPublicationError) -> Self {
        match error {
            BotPublicationError::InvalidToken => Self::InvalidBearerToken,
            BotPublicationError::Inactive => Self::forbidden("bot_inactive", error),
            BotPublicationError::MissingCapability(_) => {
                Self::forbidden("missing_capability", error)
            }
            BotPublicationError::RulesOutdated => Self::forbidden("bot_rules_outdated", error),
            BotPublicationError::OwnerConsentRequired => {
                Self::forbidden("owner_consent_required", error)
            }
            BotPublicationError::Database(error) => Self::internal(error),
        }
    }
}

impl From<BotWriteBusy> for ApiError {
    fn from(error: BotWriteBusy) -> Self {
        match error {
            BotWriteBusy::BotWriting => Self::LimitReached {
                code: "too_many_concurrent_requests",
                message: error.to_string(),
                retry_after: BOT_WRITE_RETRY_AFTER,
            },
            BotWriteBusy::DocumentWrites => Self::ServiceBusy {
                retry_after: BOT_WRITE_RETRY_AFTER,
            },
            BotWriteBusy::DocumentWritesUnavailable => Self::ServiceUnavailable {
                code: "bot_writes_unavailable",
                message: error.to_string(),
                retry_after: None,
            },
        }
    }
}

#[derive(Serialize)]
struct PrincipalResponse<'a> {
    bot: PrincipalBot<'a>,
    token: PrincipalToken<'a>,
    limits: BotRequestLimits,
}

#[derive(Serialize)]
struct PrincipalBot<'a> {
    id: IdentityId,
    username: &'a str,
    state: BotState,
    capabilities: &'a [BotCapability],
    rules_accepted: bool,
}

#[derive(Serialize)]
struct PrincipalToken<'a> {
    id: Uuid,
    expires_at: Option<&'a str>,
}

async fn show_principal(
    State(state): State<AppState>,
    principal: Option<Extension<BotPrincipal>>,
) -> Result<Response, ApiError> {
    let Extension(principal) = principal.ok_or(ApiError::InvalidBearerToken)?;
    Ok(private_json(PrincipalResponse {
        bot: PrincipalBot {
            id: principal.bot,
            username: &principal.username,
            state: BotState::Active,
            capabilities: &principal.capabilities,
            rules_accepted: principal.rules_accepted,
        },
        token: PrincipalToken {
            id: principal.token,
            expires_at: principal.expires_at.as_deref(),
        },
        limits: state.bots.describe_limits(),
    }))
}

impl From<BotError> for ApiError {
    fn from(error: BotError) -> Self {
        match error {
            BotError::NotFound => Self::NotFound,
            BotError::UsernameTaken => Self::conflict("username_taken", error),
            BotError::BotLimitReached(_) => Self::conflict("bot_limit_reached", error),
            BotError::TokenLimitReached(_) => Self::conflict("token_limit_reached", error),
            BotError::BotCreationLimitReached | BotError::TokenCreationLimitReached => {
                Self::LimitReached {
                    code: "creation_limit_reached",
                    message: error.to_string(),
                    retry_after: super::CREATION_LIMIT_RETRY_AFTER,
                }
            }
            BotError::Disabled => Self::conflict("bot_disabled", error),
            BotError::Retired => Self::conflict("bot_retired", error),
            BotError::VersionConflict => Self::conflict("bot_conflict", error),
            BotError::CredentialsChanged => Self::conflict("password_changed", error),
            BotError::CapabilityAlreadyGranted => Self::conflict("capability_granted", error),
            BotError::RequestPending => Self::conflict("request_pending", error),
            BotError::RequestClosed => Self::conflict("request_closed", error),
            BotError::OwnBotGrant => Self::forbidden("cannot_grant_own_bot", error),
            BotError::OwnBotEnable => Self::forbidden("cannot_enable_own_bot", error),
            BotError::RulesUnavailable => Self::conflict("bot_rules_unavailable", error),
            BotError::RulesNotAccepted => Self::invalid_request("rules_not_accepted", error),
            BotError::RulesOutdated => Self::conflict("bot_rules_outdated", error),
            BotError::Contribution(error) => error.into(),
            BotError::Authority(error) => error.into(),
            BotError::TokenGeneration(error) => Self::internal(error),
            BotError::Database(error) => Self::internal(error),
        }
    }
}

impl From<BotInputError> for ApiError {
    fn from(error: BotInputError) -> Self {
        let code = match error {
            BotInputError::Username(UsernameError::Reserved) => "username_reserved",
            BotInputError::Username(_) => "invalid_username",
            BotInputError::RulesNotAccepted => "rules_not_accepted",
            BotInputError::Scope => "invalid_scope",
            BotInputError::Expiry => "invalid_expiry",
            BotInputError::Capability => "invalid_capability",
            BotInputError::Note => "invalid_note",
            BotInputError::DisableReason => "invalid_reason",
            BotInputError::Description
            | BotInputError::SourceUrl
            | BotInputError::TokenName
            | BotInputError::Reason => INVALID_BOT,
        };
        Self::invalid_request(code, error)
    }
}

#[derive(Serialize)]
struct BotResponse {
    bot: Bot,
}

#[derive(Serialize)]
struct OwnBotsResponse {
    current_rules_version: Option<&'static str>,
    bots: Vec<Bot>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesAcceptance {
    version: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateBotRequest {
    username: String,
    description: String,
    source_url: Option<String>,
    rules: RulesAcceptance,
}

async fn create_bot(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    body: Result<Json<CreateBotRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    let request = read_moderation_body(body, "username, description, source_url and rules")?;
    let current_rules = state
        .bots
        .rules_version()
        .ok_or(BotError::RulesUnavailable)?;
    let details = BotDetails::parse(&request.description, request.source_url.as_deref())?;
    let bot = NewBot::parse(
        &request.username,
        details,
        &request.rules.version,
        current_rules,
    )?;

    let bot = service::create_bot(&state.db, &state.bots.limits, session.user_id, bot).await?;
    tracing::info!(bot_id = %bot.id.as_uuid(), "bot created");
    Ok(created(BotResponse { bot }))
}

async fn show_own_bots(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
) -> Result<Response, ApiError> {
    let current_rules_version = state.bots.rules_version();
    let bots = service::list_own_bots(&state.db, session.user_id, current_rules_version).await?;
    Ok(private_json(OwnBotsResponse {
        current_rules_version,
        bots,
    }))
}

async fn show_bot(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    Path(bot_id): Path<String>,
) -> Result<Response, ApiError> {
    let bot = parse_id(&bot_id)?;
    let bot =
        service::find_bot_for_viewer(&state.db, session.user_id, bot, state.bots.rules_version())
            .await?;
    Ok(private_json(BotResponse { bot }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateBotRequest {
    version: i64,
    description: Option<String>,
    #[serde(default, deserialize_with = "deserialize_present")]
    source_url: Option<Option<String>>,
}

fn deserialize_present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(deserializer).map(Some)
}

async fn update_bot(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    Path(bot_id): Path<String>,
    body: Result<Json<UpdateBotRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    let bot = parse_id(&bot_id)?;
    let request = read_moderation_body(body, "version, description and source_url")?;
    let changes = BotChanges::parse(
        request.description.as_deref(),
        request.source_url.as_ref().map(Option::as_deref),
    )?;

    let bot = service::update_bot(
        &state.db,
        session.user_id,
        bot,
        changes,
        request.version,
        state.bots.rules_version(),
    )
    .await?;
    Ok(private_json(BotResponse { bot }))
}

async fn pause_bot(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    Path(bot_id): Path<String>,
) -> Result<Response, ApiError> {
    let bot = parse_id(&bot_id)?;
    let bot = service::set_bot_paused(
        &state.db,
        session.user_id,
        bot,
        true,
        state.bots.rules_version(),
    )
    .await?;
    Ok(private_json(BotResponse { bot }))
}

async fn resume_bot(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    Path(bot_id): Path<String>,
) -> Result<Response, ApiError> {
    let bot = parse_id(&bot_id)?;
    let bot = service::set_bot_paused(
        &state.db,
        session.user_id,
        bot,
        false,
        state.bots.rules_version(),
    )
    .await?;
    Ok(private_json(BotResponse { bot }))
}

async fn retire_bot(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    Path(bot_id): Path<String>,
) -> Result<Response, ApiError> {
    let bot = parse_id(&bot_id)?;
    let bot =
        service::retire_bot(&state.db, session.user_id, bot, state.bots.rules_version()).await?;
    tracing::info!(bot_id = %bot.id.as_uuid(), "bot retired");
    Ok(private_json(BotResponse { bot }))
}

async fn accept_rules(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    Path(bot_id): Path<String>,
    body: Result<Json<RulesAcceptance>, JsonRejection>,
) -> Result<Response, ApiError> {
    let bot = parse_id(&bot_id)?;
    let request = read_moderation_body(body, "version")?;

    let bot = service::accept_bot_rules(
        &state.db,
        session.user_id,
        bot,
        &request.version,
        state.bots.rules_version(),
    )
    .await?;
    Ok(private_json(BotResponse { bot }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateTokenRequest {
    name: String,
    scopes: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_present")]
    expires_in_days: Option<Option<i64>>,
    current_password: String,
}

#[derive(Serialize)]
struct CreatedTokenResponse {
    token: BotToken,
    secret: String,
}

#[derive(Serialize)]
struct TokensResponse {
    tokens: Vec<BotToken>,
}

async fn create_token(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    Path(bot_id): Path<String>,
    body: Result<Json<CreateTokenRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    let bot = parse_id(&bot_id)?;
    let request = read_moderation_body(body, "name, scopes, expires_in_days and current_password")?;
    let token = NewToken::parse(&request.name, &request.scopes, request.expires_in_days)?;
    let verified_hash = state
        .auth
        .confirm_password(&state.db, session.user_id, request.current_password)
        .await?;

    let created_token = service::create_token(
        &state.db,
        &state.bots.limits,
        &session,
        &verified_hash,
        bot,
        token,
        state.bots.rules_version(),
    )
    .await?;
    tracing::info!(
        bot_id = %bot,
        token_id = %created_token.token.id,
        "bot token created"
    );
    Ok(created(CreatedTokenResponse {
        token: created_token.token,
        secret: created_token.secret,
    }))
}

async fn show_tokens(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    Path(bot_id): Path<String>,
) -> Result<Response, ApiError> {
    let bot = parse_id(&bot_id)?;
    let tokens = service::list_tokens(&state.db, session.user_id, bot).await?;
    Ok(private_json(TokensResponse { tokens }))
}

async fn revoke_token(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    Path((bot_id, token_id)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    let bot = parse_id(&bot_id)?;
    let token = parse_id(&token_id)?;
    service::revoke_token(&state.db, session.user_id, bot, token).await?;
    tracing::info!(bot_id = %bot, token_id = %token, "bot token revoked");
    Ok(StatusCode::NO_CONTENT.into_response())
}

#[derive(Serialize)]
struct RevokedTokensResponse {
    revoked: u64,
}

async fn revoke_all_tokens(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    Path(bot_id): Path<String>,
) -> Result<Response, ApiError> {
    let bot = parse_id(&bot_id)?;
    let revoked = service::revoke_all_bot_tokens(&state.db, session.user_id, bot).await?;
    tracing::info!(bot_id = %bot, revoked, "bot tokens revoked");
    Ok(private_json(RevokedTokensResponse { revoked }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CapabilityRequestBody {
    capability: String,
    reason: String,
}

#[derive(Serialize)]
struct CapabilityRequestResponse {
    request: BotCapabilityRequest,
}

async fn request_capability(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    Path(bot_id): Path<String>,
    body: Result<Json<CapabilityRequestBody>, JsonRejection>,
) -> Result<Response, ApiError> {
    let bot = parse_id(&bot_id)?;
    let request = read_moderation_body(body, "capability and reason")?;
    let capability = parse_capability(&request.capability)?;
    let reason = parse_request_reason(&request.reason)?;

    let request = service::request_capability(
        &state.db,
        session.user_id,
        bot,
        capability,
        &reason,
        state.bots.rules_version(),
    )
    .await?;
    Ok(created(CapabilityRequestResponse { request }))
}

#[derive(Deserialize)]
struct BotListQuery {
    state: Option<String>,
    request: Option<String>,
    owner: Option<String>,
    cursor: Option<String>,
    limit: Option<String>,
}

#[derive(Serialize)]
struct BotPageResponse {
    bots: Vec<Bot>,
    next_cursor: Option<Uuid>,
}

async fn list_bots(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    query: Result<Query<BotListQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let query = read_query(query)?;
    let invalid = |message: &'static str| ApiError::invalid_request("invalid_query", message);
    let filter = BotListFilter {
        state: query
            .state
            .as_deref()
            .map(|state| {
                BotState::parse(state)
                    .ok_or_else(|| invalid("state must be active, paused, disabled or retired"))
            })
            .transpose()?,
        open_requests: match query.request.as_deref() {
            None => false,
            Some("open") => true,
            Some(_) => return Err(invalid("request must be open")),
        },
        owner: query
            .owner
            .as_deref()
            .map(|owner| Uuid::try_parse(owner).map_err(|_| invalid("owner must be an account id")))
            .transpose()?,
    };
    let page = PageRequest::parse(query.cursor.as_deref(), query.limit.as_deref())?;

    let page = moderation::list_bots(
        &state.db,
        session.user_id,
        filter,
        page,
        state.bots.rules_version(),
    )
    .await?;
    Ok(private_json(BotPageResponse {
        bots: page.bots,
        next_cursor: page.next_cursor,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OptionalNoteBody {
    note: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoteBody {
    note: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DisableBody {
    reason: String,
}

fn read_optional_note(
    body: Result<Option<Json<OptionalNoteBody>>, JsonRejection>,
) -> Result<Option<String>, ApiError> {
    let body = body.map_err(|_| {
        ApiError::invalid_request(
            "invalid_request_body",
            "request body must be empty or a JSON object with note",
        )
    })?;
    Ok(body
        .and_then(|Json(body)| body.note)
        .as_deref()
        .map(parse_decision_note)
        .transpose()?)
}

fn parse_capability_path(input: &str) -> Result<BotCapability, ApiError> {
    parse_capability(input).map_err(|_| ApiError::NotFound)
}

async fn grant_capability(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    Path((bot_id, capability)): Path<(String, String)>,
    body: Result<Option<Json<OptionalNoteBody>>, JsonRejection>,
) -> Result<Response, ApiError> {
    let bot = parse_id(&bot_id)?;
    let capability = parse_capability_path(&capability)?;
    let note = read_optional_note(body)?;

    let bot = moderation::grant_capability(
        &state.db,
        session.user_id,
        bot,
        capability,
        note.as_deref(),
        state.bots.rules_version(),
    )
    .await?;
    tracing::info!(bot_id = %bot.id.as_uuid(), capability = capability.key(), "bot capability granted");
    Ok(private_json(BotResponse { bot }))
}

async fn revoke_capability(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    Path((bot_id, capability)): Path<(String, String)>,
    body: Result<Option<Json<OptionalNoteBody>>, JsonRejection>,
) -> Result<Response, ApiError> {
    let bot = parse_id(&bot_id)?;
    let capability = parse_capability_path(&capability)?;
    let note = read_optional_note(body)?;

    let bot = moderation::revoke_capability(
        &state.db,
        session.user_id,
        bot,
        capability,
        note.as_deref(),
        state.bots.rules_version(),
    )
    .await?;
    tracing::info!(bot_id = %bot.id.as_uuid(), capability = capability.key(), "bot capability revoked");
    Ok(private_json(BotResponse { bot }))
}

async fn decline_request(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    Path((bot_id, request_id)): Path<(String, String)>,
    body: Result<Json<NoteBody>, JsonRejection>,
) -> Result<Response, ApiError> {
    let bot = parse_id(&bot_id)?;
    let request = parse_id(&request_id)?;
    let note = parse_decision_note(&read_moderation_body(body, "note")?.note)?;

    let bot = moderation::decline_request(
        &state.db,
        session.user_id,
        bot,
        request,
        &note,
        state.bots.rules_version(),
    )
    .await?;
    tracing::info!(bot_id = %bot.id.as_uuid(), request_id = %request, "bot capability request declined");
    Ok(private_json(BotResponse { bot }))
}

async fn disable_bot(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    Path(bot_id): Path<String>,
    body: Result<Json<DisableBody>, JsonRejection>,
) -> Result<Response, ApiError> {
    let bot = parse_id(&bot_id)?;
    let reason = parse_disable_reason(&read_moderation_body(body, "reason")?.reason)?;

    let bot = moderation::disable_bot(
        &state.db,
        session.user_id,
        bot,
        &reason,
        state.bots.rules_version(),
    )
    .await?;
    tracing::info!(bot_id = %bot.id.as_uuid(), "bot disabled");
    Ok(private_json(BotResponse { bot }))
}

async fn enable_bot(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    Path(bot_id): Path<String>,
) -> Result<Response, ApiError> {
    let bot = parse_id(&bot_id)?;
    let bot =
        moderation::enable_bot(&state.db, session.user_id, bot, state.bots.rules_version()).await?;
    tracing::info!(bot_id = %bot.id.as_uuid(), "bot enabled");
    Ok(private_json(BotResponse { bot }))
}

fn created<T: Serialize>(body: T) -> Response {
    let mut response = private_json(body);
    *response.status_mut() = StatusCode::CREATED;
    response
}

fn parse_id(input: &str) -> Result<Uuid, ApiError> {
    Uuid::try_parse(input).map_err(|_| ApiError::NotFound)
}
