// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Router,
    body::Body,
    extract::State,
    http::{
        HeaderValue,
        header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE},
    },
    response::{IntoResponse, Response},
    routing::get,
};
use tracing::Instrument;

use super::{
    service::{AccountExport, read_export_time, run_export},
    stream::open_export,
};
use crate::{
    accounts::{CurrentSession, find_exported_account},
    error::ApiError,
    state::AppState,
};

const JSON: HeaderValue = HeaderValue::from_static("application/json");
const NO_STORE: HeaderValue = HeaderValue::from_static("no-store");

pub(crate) fn routes() -> Router<AppState> {
    Router::new().route("/api/v1/account/export", get(export_account))
}

async fn export_account(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
) -> Result<Response, ApiError> {
    let running = state.account_exports.begin(session.user_id)?;
    let account = find_exported_account(&state.db, session.user_id)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| {
            ApiError::unauthenticated("unauthenticated", "a valid session is required")
        })?;
    let exported_at = read_export_time(&state.db)
        .await
        .map_err(ApiError::internal)?;
    let attachment = attachment_header(&account.username)?;

    let (writer, body) = open_export();
    let export = AccountExport {
        id: session.user_id,
        account,
        exported_at,
        running,
    };
    tokio::spawn(run_export(state.db, export, writer).in_current_span());
    Ok(respond_with_attachment(attachment, body))
}

fn attachment_header(username: &str) -> Result<HeaderValue, ApiError> {
    HeaderValue::try_from(format!(
        "attachment; filename=\"rhemon-export-{username}.json\""
    ))
    .map_err(ApiError::internal)
}

fn respond_with_attachment(attachment: HeaderValue, body: Body) -> Response {
    (
        [
            (CONTENT_TYPE, JSON),
            (CACHE_CONTROL, NO_STORE),
            (CONTENT_DISPOSITION, attachment),
        ],
        body,
    )
        .into_response()
}
