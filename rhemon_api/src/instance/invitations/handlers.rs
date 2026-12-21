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
    models::{
        Invitation, InvitationExpiry, InvitationFilter, InvitationInputError, InvitationKind,
        InvitationStatus, NewInvitation,
    },
    service::{self, InvitationError},
};
use crate::{
    accounts::{ContributorSession, CurrentSession, private_json},
    error::{ApiError, ErrorDetails},
    moderation::{PageRequest, read_moderation_body, read_query},
    query_parameters::parse_optional_parameter,
    state::AppState,
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/instance/invitations",
            get(show_invitations).post(add_invitation),
        )
        .route(
            "/api/v1/instance/invitations/{invitation_id}",
            get(show_one_invitation),
        )
        .route(
            "/api/v1/instance/invitations/{invitation_id}/revoke",
            post(revoke_one_invitation),
        )
}

impl From<InvitationInputError> for ApiError {
    fn from(error: InvitationInputError) -> Self {
        let field = match error {
            InvitationInputError::Email(error) => {
                return Self::invalid_request("invalid_email", error);
            }
            InvitationInputError::ExpiresAt | InvitationInputError::ValidityDays => "expires_at",
            InvitationInputError::Note => "note",
        };
        let mut details = ErrorDetails::new();
        details.insert("field".to_owned(), field.into());
        Self::invalid_request_with_details("invalid_invitation", error, details)
    }
}

impl From<InvitationError> for ApiError {
    fn from(error: InvitationError) -> Self {
        match error {
            InvitationError::NotFound => Self::NotFound,
            InvitationError::Redeemed => Self::conflict("invitation_redeemed", error),
            InvitationError::Revoked => Self::conflict("invitation_revoked", error),
            InvitationError::ExpiryNotInFuture => InvitationInputError::ExpiresAt.into(),
            InvitationError::Random(_) => Self::internal(error),
            InvitationError::Authority(error) => error.into(),
            InvitationError::Database(error) => Self::internal(error),
        }
    }
}

#[derive(Serialize)]
struct InvitationResponse {
    invitation: Invitation,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreationRequest {
    email: Option<String>,
    expires_at: Option<String>,
    note: Option<String>,
}

async fn add_invitation(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    body: Result<Json<CreationRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    let request = read_moderation_body(body, "email, expires_at and note")?;
    let expiry = request
        .expires_at
        .map_or(InvitationExpiry::Never, InvitationExpiry::At);
    let invitation =
        NewInvitation::parse(request.email.as_deref(), expiry, request.note.as_deref())?;
    state
        .invitations
        .record_creation(session.user_id)
        .map_err(|limited| ApiError::RateLimited {
            retry_after: limited.retry_after,
        })?;

    let created = service::create_invitation(
        &state.db,
        &state.invitations.public_app_url,
        Some(session.user_id),
        invitation,
    )
    .await?;
    tracing::info!(invitation_id = %created.invitation.id, "invitation created");
    let mut response = private_json(created);
    *response.status_mut() = StatusCode::CREATED;
    Ok(response)
}

#[derive(Deserialize)]
struct InvitationQuery {
    status: Option<String>,
    kind: Option<String>,
    cursor: Option<String>,
    limit: Option<String>,
}

async fn show_invitations(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    query: Result<Query<InvitationQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let query = read_query(query)?;
    let filter = InvitationFilter {
        status: parse_optional_parameter(
            query.status.as_deref(),
            InvitationStatus::parse,
            "status must be active, pending_verification, redeemed, expired or revoked",
        )?,
        kind: parse_optional_parameter(
            query.kind.as_deref(),
            InvitationKind::parse,
            "kind must be personal or transferable",
        )?,
    };
    let page = PageRequest::parse(query.cursor.as_deref(), query.limit.as_deref())?;
    let invitations =
        service::list_invitations(&state.db, Some(session.user_id), filter, page).await?;
    Ok(private_json(invitations))
}

async fn show_one_invitation(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    Path(invitation_id): Path<String>,
) -> Result<Response, ApiError> {
    let id = parse_id(&invitation_id)?;
    let invitation = service::show_invitation(&state.db, session.user_id, id).await?;
    Ok(private_json(InvitationResponse { invitation }))
}

async fn revoke_one_invitation(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    Path(invitation_id): Path<String>,
) -> Result<Response, ApiError> {
    let id = parse_id(&invitation_id)?;
    let invitation = service::revoke_invitation(&state.db, Some(session.user_id), id).await?;
    tracing::info!(invitation_id = %invitation.id, "invitation revoked");
    Ok(private_json(InvitationResponse { invitation }))
}

fn parse_id(input: &str) -> Result<Uuid, ApiError> {
    Uuid::try_parse(input).map_err(|_| ApiError::NotFound)
}
