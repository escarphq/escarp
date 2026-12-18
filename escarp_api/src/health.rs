// SPDX-License-Identifier: AGPL-3.0-only

use axum::{Json, Router, extract::State, routing::get};
use serde::Serialize;

use crate::{database, error::ApiError, state::AppState};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/health/live", get(report_liveness))
        .route("/health/ready", get(report_readiness))
}

#[derive(Serialize)]
struct HealthStatus {
    status: &'static str,
}

async fn report_liveness() -> Json<HealthStatus> {
    Json(HealthStatus { status: "ok" })
}

async fn report_readiness(State(state): State<AppState>) -> Result<Json<HealthStatus>, ApiError> {
    database::verify_database_connection(&state.db)
        .await
        .map_err(ApiError::DatabaseUnavailable)?;
    Ok(Json(HealthStatus { status: "ready" }))
}
