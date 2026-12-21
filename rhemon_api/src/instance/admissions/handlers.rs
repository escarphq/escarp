// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Router,
    extract::{Path, Query, State, rejection::QueryRejection},
    http::StatusCode,
    response::Response,
    routing::get,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    models::{
        AccountSelector, Admission, AdmissionFilter, AdmissionPageRequest, parse_source,
        parse_username_prefix,
    },
    service::{self, AdmissionError},
};
use crate::{
    accounts::{ContributorSession, CurrentSession, private_json},
    error::ApiError,
    pagination::{PageSize, TimestampCursor},
    query_parameters::parse_optional_parameter,
    state::AppState,
};

pub(in crate::instance) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/instance/admissions", get(show_admissions))
        .route(
            "/api/v1/instance/admissions/{identity_id}",
            get(show_admission)
                .put(grant_one_admission)
                .delete(withdraw_one_admission),
        )
}

impl From<AdmissionError> for ApiError {
    fn from(error: AdmissionError) -> Self {
        match error {
            AdmissionError::UnknownAccount | AdmissionError::NotAdmitted => Self::NotFound,
            AdmissionError::AccountNotEligible => Self::conflict("account_not_eligible", error),
            AdmissionError::CannotWithdrawOwnAdmission => {
                Self::conflict("cannot_withdraw_own_admission", error)
            }
            AdmissionError::ActorNotAdmitted => Self::forbidden("instance_access_required", error),
            AdmissionError::Authority(error) => error.into(),
            AdmissionError::Database(error) => Self::internal(error),
        }
    }
}

#[derive(Deserialize)]
struct AdmissionListQuery {
    username: Option<String>,
    source: Option<String>,
    cursor: Option<String>,
    limit: Option<String>,
}

impl AdmissionListQuery {
    fn parse(self) -> Result<(AdmissionFilter, AdmissionPageRequest), ApiError> {
        let filter = AdmissionFilter {
            username_prefix: parse_optional_parameter(
                self.username.as_deref(),
                parse_username_prefix,
                "username must be the beginning of a username",
            )?,
            source: parse_optional_parameter(
                self.source.as_deref(),
                parse_source,
                "source must be invitation, administrator or command_line",
            )?,
        };
        let before = self
            .cursor
            .as_deref()
            .map(|cursor| {
                TimestampCursor::parse(cursor).ok_or_else(|| {
                    ApiError::invalid_request(
                        "invalid_cursor",
                        "cursor must be a value returned as next_cursor",
                    )
                })
            })
            .transpose()?;
        let size = PageSize::parse(self.limit.as_deref())
            .map_err(|error| ApiError::invalid_request("invalid_limit", error))?;
        Ok((filter, AdmissionPageRequest { before, size }))
    }
}

#[derive(Serialize)]
struct AdmissionResponse {
    admission: Option<Admission>,
}

async fn show_admissions(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    query: Result<Query<AdmissionListQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let Query(query) = query.map_err(|_| {
        ApiError::invalid_request("invalid_query", "the query parameters are malformed")
    })?;
    let (filter, page) = query.parse()?;
    let admissions = service::list_admissions(&state.db, session.user_id, &filter, page).await?;
    Ok(private_json(admissions))
}

async fn show_admission(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    Path(identity_id): Path<String>,
) -> Result<Response, ApiError> {
    let account = parse_id(&identity_id)?;
    let admission = service::find_admission(&state.db, session.user_id, account).await?;
    Ok(private_json(AdmissionResponse { admission }))
}

async fn grant_one_admission(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    Path(identity_id): Path<String>,
) -> Result<Response, ApiError> {
    let account = AccountSelector::Id(parse_id(&identity_id)?);
    let grant = service::grant_admission(&state.db, Some(session.user_id), &account).await?;
    let status = if grant.newly_admitted {
        tracing::info!(identity_id = %grant.admission.account.id, "account admitted");
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    let mut response = private_json(AdmissionResponse {
        admission: Some(grant.admission),
    });
    *response.status_mut() = status;
    Ok(response)
}

async fn withdraw_one_admission(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    Path(identity_id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let id = parse_id(&identity_id)?;
    let account = AccountSelector::Id(id);
    service::withdraw_admission(&state.db, Some(session.user_id), &account).await?;
    tracing::info!(identity_id = %id, "admission withdrawn");
    Ok(StatusCode::NO_CONTENT)
}

fn parse_id(input: &str) -> Result<Uuid, ApiError> {
    Uuid::try_parse(input).map_err(|_| ApiError::NotFound)
}
