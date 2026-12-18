// SPDX-License-Identifier: AGPL-3.0-only

use axum::{Json, Router, routing::get};
use serde::Serialize;

pub fn routes() -> Router {
    Router::new().route("/health/live", get(report_liveness))
}

#[derive(Serialize)]
struct HealthStatus {
    status: &'static str,
}

async fn report_liveness() -> Json<HealthStatus> {
    Json(HealthStatus { status: "ok" })
}
