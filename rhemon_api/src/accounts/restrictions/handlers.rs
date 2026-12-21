// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Json, Router,
    extract::{
        Path, Query, State,
        rejection::{JsonRejection, QueryRejection},
    },
    http::StatusCode,
    response::Response,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    extract::ContributorSession,
    service::{self, RestrictionError},
};
use crate::{
    accounts::{CurrentSession, private_json},
    error::ApiError,
    moderation::{
        HistoryQuery, ListQuery, ModerationNotice, NoticeField, NoticeRequest, parse_history_query,
        parse_internal_note, parse_list_query, read_moderation_body,
    },
    state::AppState,
};

const INVALID_RESTRICTION: &str = "invalid_restriction";

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/account/restriction", get(show_own_restriction))
        .route(
            "/api/v1/identities/{identity_id}/restrictions",
            get(show_identity_restrictions).post(add_restriction),
        )
        .route("/api/v1/restrictions", get(show_restrictions))
        .route(
            "/api/v1/restrictions/{restriction_id}/lift",
            post(lift_one_restriction),
        )
}

impl From<RestrictionError> for ApiError {
    fn from(error: RestrictionError) -> Self {
        match error {
            RestrictionError::NotFound => Self::NotFound,
            RestrictionError::CannotRestrictSelf => Self::conflict("cannot_restrict_self", error),
            RestrictionError::AlreadyRestricted => Self::conflict("already_restricted", error),
            RestrictionError::Ended => Self::conflict("restriction_ended", error),
            RestrictionError::ExpiryNotInFuture => {
                NoticeField::ExpiresAt.reject(INVALID_RESTRICTION)
            }
            RestrictionError::Authority(error) => error.into(),
            RestrictionError::Database(error) => Self::internal(error),
        }
    }
}

#[derive(Serialize)]
struct RestrictionResponse<T> {
    restriction: T,
}

async fn show_own_restriction(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
) -> Result<Response, ApiError> {
    let restriction = service::find_own_restriction(&state.db, session.user_id)
        .await
        .map_err(ApiError::internal)?;
    Ok(private_json(RestrictionResponse { restriction }))
}

async fn add_restriction(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    Path(identity_id): Path<String>,
    body: Result<Json<NoticeRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    let identity = parse_id(&identity_id)?;
    let request = read_moderation_body(body, "reason, internal_note and expires_at")?;
    let notice =
        ModerationNotice::parse(request).map_err(|field| field.reject(INVALID_RESTRICTION))?;

    let restriction =
        service::restrict_identity(&state.db, session.user_id, identity, &notice).await?;
    tracing::info!(restriction_id = %restriction.id, "account restricted");
    let mut response = private_json(RestrictionResponse { restriction });
    *response.status_mut() = StatusCode::CREATED;
    Ok(response)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LiftRequest {
    internal_note: Option<String>,
}

async fn lift_one_restriction(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    Path(restriction_id): Path<String>,
    body: Result<Json<LiftRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    let id = parse_id(&restriction_id)?;
    let request = read_moderation_body(body, "internal_note")?;
    let note = parse_internal_note(request.internal_note.as_deref())
        .map_err(|field| field.reject(INVALID_RESTRICTION))?;

    let restriction =
        service::lift_restriction(&state.db, session.user_id, id, note.as_deref()).await?;
    tracing::info!(restriction_id = %restriction.id, "account restriction lifted");
    Ok(private_json(RestrictionResponse { restriction }))
}

async fn show_identity_restrictions(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    Path(identity_id): Path<String>,
    query: Result<Query<HistoryQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let identity = parse_id(&identity_id)?;
    let page = parse_history_query(query)?;
    let restrictions =
        service::list_identity_restrictions(&state.db, session.user_id, identity, page).await?;
    Ok(private_json(restrictions))
}

async fn show_restrictions(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    query: Result<Query<ListQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let (filter, page) = parse_list_query(query)?;
    let restrictions = service::list_restrictions(&state.db, session.user_id, filter, page).await?;
    Ok(private_json(restrictions))
}

fn parse_id(input: &str) -> Result<Uuid, ApiError> {
    Uuid::try_parse(input).map_err(|_| ApiError::NotFound)
}
