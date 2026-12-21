// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Json, Router,
    extract::{State, rejection::JsonRejection},
    response::Response,
    routing::get,
};
use serde::Serialize;

use super::{
    SettingsChange, SettingsError, SettingsRecord, change_settings, read_settings,
    read_settings_record,
};
use crate::{
    accounts::{ContributorSession, CurrentSession, private_json},
    error::ApiError,
    state::AppState,
};

pub(in crate::instance) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/instance", get(show_instance))
        .route(
            "/api/v1/instance/settings",
            get(show_settings).patch(update_settings),
        )
}

impl From<SettingsError> for ApiError {
    fn from(error: SettingsError) -> Self {
        match error {
            SettingsError::OwnAdmissionMissing => Self::conflict("own_admission_missing", error),
            SettingsError::Authority(error) => error.into(),
            SettingsError::Database(error) => Self::internal(error),
        }
    }
}

#[derive(Serialize)]
struct SettingsResponse {
    settings: SettingsRecord,
}

async fn show_instance(State(state): State<AppState>) -> Result<Response, ApiError> {
    let settings = read_settings(&state.db).await.map_err(ApiError::internal)?;
    Ok(private_json(settings))
}

async fn show_settings(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
) -> Result<Response, ApiError> {
    let settings = read_settings_record(&state.db, Some(session.user_id)).await?;
    Ok(private_json(SettingsResponse { settings }))
}

async fn update_settings(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    body: Result<Json<SettingsChange>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(change) = body.map_err(|_| {
        ApiError::invalid_request(
            "invalid_request_body",
            "request body must be a JSON object with access, registration or both",
        )
    })?;
    if change.is_empty() {
        return Err(ApiError::invalid_request(
            "invalid_instance_settings",
            "at least one of access and registration is required",
        ));
    }
    let settings = change_settings(&state.db, Some(session.user_id), change).await?;
    Ok(private_json(SettingsResponse { settings }))
}
