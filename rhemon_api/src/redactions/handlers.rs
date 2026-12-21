// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Json, Router,
    extract::{FromRequest, Query, Request, State, rejection::QueryRejection},
    http::{HeaderValue, StatusCode, header::CACHE_CONTROL},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use super::{
    errors::RedactionError,
    models::{RawRequest, RedactionRequest},
    profile::{ProfileOutcome, ProfileRedactionRequest, redact_profile},
    register::deliver_entries,
    repository::{self, StoredRedaction},
    service::{Outcome, redact_article},
};
use crate::{
    accounts::{CsrfProtectedSession, CurrentSession},
    articles::reject_request_body,
    error::ApiError,
    permissions::{Permission, authorize},
    state::AppState,
};

const NO_STORE: HeaderValue = HeaderValue::from_static("no-store");
const DEFAULT_PAGE_SIZE: u16 = 50;
const MAX_PAGE_SIZE: u16 = 100;

pub(crate) fn routes() -> Router<AppState> {
    Router::new().route(
        "/api/v1/redactions",
        get(list_redactions).post(redact_content),
    )
}

fn no_store(response: Result<Response, ApiError>) -> Response {
    let response = response.unwrap_or_else(IntoResponse::into_response);
    ([(CACHE_CONTROL, NO_STORE)], response).into_response()
}

async fn redact_content(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    request: Request,
) -> Response {
    no_store(execute_request(&state, session.user_id, request).await)
}

async fn execute_request(
    state: &AppState,
    actor: crate::accounts::IdentityId,
    request: Request,
) -> Result<Response, ApiError> {
    authorize(&state.db, actor, &[Permission::ContentRedact])
        .await
        .map_err(RedactionError::from)?;
    let Json(raw) = Json::<RawRequest>::from_request(request, state)
        .await
        .map_err(|rejection| {
            reject_request_body(
                &rejection,
                "id, category, case_reference, dry_run, subject and targets",
            )
        })?;
    if raw.subject.kind == "profile" {
        return execute_profile_request(state, actor, raw).await;
    }
    let request = RedactionRequest::try_from(raw)?;
    if !request.dry_run && state.redaction_register.is_none() {
        return Err(register_unavailable());
    }
    let media_ids: Vec<Uuid> = request.targets.media.iter().copied().collect();
    if !request.targets.media.is_empty() {
        authorize(&state.db, actor, &[Permission::MediaRemove])
            .await
            .map_err(RedactionError::from)?;
    }
    let outcome = redact_article(&state.db, &state.document_reads, actor, request).await?;
    Ok(match outcome {
        Outcome::DryRun(body) => (StatusCode::OK, Json(body)).into_response(),
        Outcome::Created(mut body) => {
            deliver_pending(state, body.id, &mut body.register, &media_ids).await;
            (StatusCode::CREATED, Json(body)).into_response()
        }
        Outcome::Replayed(mut body) => {
            deliver_pending(state, body.id, &mut body.register, &media_ids).await;
            (StatusCode::OK, Json(body)).into_response()
        }
    })
}

async fn execute_profile_request(
    state: &AppState,
    actor: crate::accounts::IdentityId,
    raw: RawRequest,
) -> Result<Response, ApiError> {
    let request = ProfileRedactionRequest::try_from(raw)?;
    if !request.is_dry_run() && state.redaction_register.is_none() {
        return Err(register_unavailable());
    }
    let outcome = redact_profile(&state.db, &state.document_reads, actor, request).await?;
    Ok(match outcome {
        ProfileOutcome::DryRun(body) => (StatusCode::OK, Json(body)).into_response(),
        ProfileOutcome::Created(mut body) => {
            deliver_pending(state, body.id, &mut body.register, &[]).await;
            (StatusCode::CREATED, Json(body)).into_response()
        }
        ProfileOutcome::Replayed(mut body) => {
            deliver_pending(state, body.id, &mut body.register, &[]).await;
            (StatusCode::OK, Json(body)).into_response()
        }
    })
}

pub(crate) fn register_unavailable() -> ApiError {
    ApiError::ServiceUnavailable {
        code: "redaction_register_unavailable",
        message: "no takedown register is configured".to_owned(),
        retry_after: None,
    }
}

async fn deliver_pending(
    state: &AppState,
    redaction_id: Uuid,
    register_status: &mut &'static str,
    media_ids: &[Uuid],
) {
    let Some(register) = &state.redaction_register else {
        return;
    };
    let mut entries = media_ids.to_vec();
    if *register_status == "pending" {
        entries.push(redaction_id);
    }
    if entries.is_empty() {
        return;
    }
    if let Err(error) = deliver_entries(&state.db, register, &entries).await {
        tracing::error!(%error, %redaction_id, "takedown register delivery failed");
        return;
    }
    if *register_status != "pending" {
        return;
    }
    match repository::find_register_status_of(&state.db, redaction_id).await {
        Ok(true) => *register_status = "written",
        Ok(false) => {}
        Err(error) => {
            tracing::error!(%error, %redaction_id, "reading the register status failed")
        }
    }
}

#[derive(Deserialize)]
struct ListQuery {
    before: Option<Uuid>,
    limit: Option<u16>,
}

#[derive(Serialize)]
struct SubjectResponse {
    #[serde(rename = "type")]
    kind: String,
    id: Uuid,
}

#[derive(Serialize)]
struct AffectedResponse {
    redacted_revisions: i64,
    remapped_revisions: i64,
    drafts: usize,
    addresses: usize,
    address_change_reasons: usize,
}

#[derive(Serialize)]
struct StoredRedactionResponse {
    id: Uuid,
    actor_id: Option<Uuid>,
    category: String,
    case_reference: String,
    subject: SubjectResponse,
    targets: Value,
    affected: AffectedResponse,
    replay_of: Option<Uuid>,
    created_at: String,
    register: &'static str,
}

impl From<StoredRedaction> for StoredRedactionResponse {
    fn from(stored: StoredRedaction) -> Self {
        let count = |key: &str| {
            stored
                .affected
                .get(key)
                .and_then(Value::as_array)
                .map_or(0, Vec::len)
        };
        Self {
            actor_id: stored.actor_id,
            category: stored.category,
            case_reference: stored.case_reference,
            subject: SubjectResponse {
                kind: stored.subject_type,
                id: stored.subject_id,
            },
            affected: AffectedResponse {
                redacted_revisions: stored.redacted_revisions,
                remapped_revisions: stored.remapped_revisions,
                drafts: stored
                    .affected
                    .get("drafts")
                    .and_then(Value::as_u64)
                    .and_then(|drafts| usize::try_from(drafts).ok())
                    .unwrap_or(0),
                addresses: count("addresses"),
                address_change_reasons: count("address_change_reasons"),
            },
            targets: stored.targets,
            replay_of: stored.replay_of,
            created_at: stored.created_at,
            register: if stored.written { "written" } else { "pending" },
            id: stored.id,
        }
    }
}

#[derive(Serialize)]
struct ListResponse {
    redactions: Vec<StoredRedactionResponse>,
    next_before: Option<Uuid>,
}

async fn list_redactions(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    query: Result<Query<ListQuery>, QueryRejection>,
) -> Response {
    no_store(show_redactions(&state, session.user_id, query).await)
}

async fn show_redactions(
    state: &AppState,
    actor: crate::accounts::IdentityId,
    query: Result<Query<ListQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    authorize(
        &state.db,
        actor,
        &[Permission::ContentRedact, Permission::AuditLogRead],
    )
    .await
    .map_err(RedactionError::from)?;
    let invalid = || {
        ApiError::invalid_request(
            "invalid_query",
            "before must be a redaction id and limit a number from 1 to 100",
        )
    };
    let Query(query) = query.map_err(|_| invalid())?;
    let limit = query.limit.unwrap_or(DEFAULT_PAGE_SIZE);
    if !(1..=MAX_PAGE_SIZE).contains(&limit) {
        return Err(invalid());
    }
    let mut connection = state.db.acquire().await.map_err(ApiError::internal)?;
    let rows = repository::list_redactions(&mut connection, query.before, i64::from(limit))
        .await
        .map_err(ApiError::internal)?;
    let next_before = (rows.len() == usize::from(limit))
        .then(|| rows.last().map(|row| row.id))
        .flatten();
    Ok(Json(ListResponse {
        redactions: rows
            .into_iter()
            .map(StoredRedactionResponse::from)
            .collect(),
        next_before,
    })
    .into_response())
}
