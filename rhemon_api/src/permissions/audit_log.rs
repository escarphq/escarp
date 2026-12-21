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
    audit::{
        ActionFilter, ActorFilter, AuditEntry, AuditFilter, TargetType, UtcTimestamp,
        list_audit_entries,
    },
    error::ApiError,
    query_parameters::parse_optional_parameter,
    state::AppState,
};

const DEFAULT_PAGE_SIZE: u16 = 50;
const MAX_PAGE_SIZE: u16 = 100;

#[derive(Deserialize)]
pub(super) struct AuditLogQuery {
    before: Option<Uuid>,
    limit: Option<u16>,
    actor: Option<String>,
    action: Option<String>,
    target_type: Option<String>,
    target_id: Option<Uuid>,
    from: Option<String>,
    until: Option<String>,
}

fn parse_filter(query: &AuditLogQuery) -> Result<AuditFilter, ApiError> {
    Ok(AuditFilter {
        actor: parse_optional_parameter(
            query.actor.as_deref(),
            ActorFilter::parse,
            "actor must be a username or an identifier",
        )?,
        action: parse_optional_parameter(
            query.action.as_deref(),
            ActionFilter::parse,
            "action must be an action such as role.created or a domain such as role.*",
        )?,
        target_type: parse_optional_parameter(
            query.target_type.as_deref(),
            TargetType::parse,
            "target_type must consist of lowercase letters and underscores",
        )?,
        target_id: query.target_id,
        from: parse_optional_parameter(
            query.from.as_deref(),
            UtcTimestamp::parse,
            "from must be a UTC time such as 2026-12-21T09:30:00Z",
        )?,
        until: parse_optional_parameter(
            query.until.as_deref(),
            UtcTimestamp::parse,
            "until must be a UTC time such as 2026-12-21T09:30:00Z",
        )?,
    })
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
            "before must be an entry id, target_id an identifier and limit a number from 1 to 100",
        )
    };
    let Query(query) = query.map_err(|_| invalid_query())?;
    let limit = query.limit.unwrap_or(DEFAULT_PAGE_SIZE);
    if !(1..=MAX_PAGE_SIZE).contains(&limit) {
        return Err(invalid_query());
    }

    let filter = parse_filter(&query)?;
    let entries = list_audit_entries(&state.db, &filter, query.before, i64::from(limit))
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
