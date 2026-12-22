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
    if state.register_mismatch.is_set() {
        return Err(ApiError::ServiceUnavailable {
            code: "redaction_register_mismatch",
            message: "the takedown register no longer matches the database".to_owned(),
            retry_after: None,
        });
    }
    if let Some(task) = state.background_tasks.stopped_task() {
        tracing::warn!(
            task,
            "readiness check failed because a background task stopped"
        );
        return Err(ApiError::ServiceUnavailable {
            code: "background_task_stopped",
            message: "a background task has stopped".to_owned(),
            retry_after: None,
        });
    }
    database::verify_database_connection(&state.db)
        .await
        .map_err(ApiError::DatabaseUnavailable)?;
    Ok(Json(HealthStatus { status: "ready" }))
}
