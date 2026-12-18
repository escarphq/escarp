// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    extract::{Query, State, rejection::QueryRejection},
    response::Response,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{catalog::Permission, service::authorize};
use crate::{
    accounts::{CurrentSession, private_json},
    audit::{AuditEntry, list_audit_entries},
    error::ApiError,
    state::AppState,
};

const DEFAULT_PAGE_SIZE: u16 = 50;
const MAX_PAGE_SIZE: u16 = 100;

#[derive(Deserialize)]
pub(super) struct AuditLogQuery {
    before: Option<Uuid>,
    limit: Option<u16>,
}

#[derive(Serialize)]
struct AuditLogResponse {
    entries: Vec<AuditEntry>,
    next_before: Option<Uuid>,
}

pub(super) async fn show_audit_log(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    query: Result<Query<AuditLogQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    authorize(&state.db, session.user_id, &[Permission::AuditLogRead]).await?;
    let invalid_query = || {
        ApiError::invalid_request(
            "invalid_query",
            "before must be an entry id and limit a number from 1 to 100",
        )
    };
    let Query(query) = query.map_err(|_| invalid_query())?;
    let limit = query.limit.unwrap_or(DEFAULT_PAGE_SIZE);
    if !(1..=MAX_PAGE_SIZE).contains(&limit) {
        return Err(invalid_query());
    }

    let entries = list_audit_entries(&state.db, query.before, i64::from(limit))
        .await
        .map_err(ApiError::internal)?;
    let next_before = (entries.len() == usize::from(limit))
        .then(|| entries.last().map(|entry| entry.id))
        .flatten();
    Ok(private_json(AuditLogResponse {
        entries,
        next_before,
    }))
}
