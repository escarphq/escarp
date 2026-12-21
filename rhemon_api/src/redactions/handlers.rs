// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{FromRequest, Path, Query, Request, State, rejection::QueryRejection},
    http::{HeaderValue, StatusCode, header::CACHE_CONTROL},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use super::{
    errors::RedactionError,
    models::{RawRequest, RedactionRequest, is_redaction_case_reference},
    profile::{ProfileOutcome, ProfileRedactionRequest, redact_profile},
    register::{CaseCheckError, CaseReport, check_redaction_case, deliver_entries},
    repository::{self, StoredRedaction},
    service::{Outcome, redact_article},
};
use crate::{
    accounts::{ContributorSession, CurrentSession},
    articles::reject_request_body,
    error::ApiError,
    permissions::{Permission, authorize},
    state::AppState,
};

const NO_STORE: HeaderValue = HeaderValue::from_static("no-store");
const DEFAULT_PAGE_SIZE: u16 = 50;
const MAX_PAGE_SIZE: u16 = 100;

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/redactions",
            get(list_redactions).post(redact_content),
        )
        .route(
            "/api/v1/redactions/cases/{case_reference}/check",
            get(check_case),
        )
}

fn no_store(response: Result<Response, ApiError>) -> Response {
    let response = response.unwrap_or_else(IntoResponse::into_response);
    ([(CACHE_CONTROL, NO_STORE)], response).into_response()
}

async fn redact_content(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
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
    case_reference: Option<String>,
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
            "before must be a redaction id, limit a number from 1 to 100 and case_reference a case reference",
        )
    };
    let Query(query) = query.map_err(|_| invalid())?;
    let limit = query.limit.unwrap_or(DEFAULT_PAGE_SIZE);
    if !(1..=MAX_PAGE_SIZE).contains(&limit) {
        return Err(invalid());
    }
    let case_reference = query.case_reference.as_deref();
    if !case_reference.is_none_or(is_redaction_case_reference) {
        return Err(invalid());
    }
    let mut connection = state.db.acquire().await.map_err(ApiError::internal)?;
    let rows = repository::list_redactions(
        &mut connection,
        case_reference,
        query.before,
        i64::from(limit),
    )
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

#[derive(Serialize)]
struct ArticleHitResponse {
    article_id: Uuid,
    revision_id: Uuid,
    element_ids: Vec<Uuid>,
}

#[derive(Serialize)]
struct ProfileHitResponse {
    profile_id: Uuid,
    element_id: Uuid,
}

#[derive(Serialize)]
struct RenamedHitResponse {
    article_id: Uuid,
    revision_id: Uuid,
    element_id: Uuid,
}

#[derive(Serialize)]
struct TranslationResponse {
    article_id: Uuid,
    source_revision_id: Option<Uuid>,
}

#[derive(Serialize)]
struct TreatedRevisionResponse {
    redaction_id: Uuid,
    revision_id: Uuid,
    treatment: String,
}

#[derive(Serialize)]
struct RegisterEntryResponse {
    kind: &'static str,
    id: Uuid,
    register: &'static str,
}

#[derive(Serialize)]
struct CaseCheckResponse {
    case_reference: String,
    article_hits: Vec<ArticleHitResponse>,
    article_hits_truncated: bool,
    profile_hits: Vec<ProfileHitResponse>,
    renamed_hits: Vec<RenamedHitResponse>,
    translations: Vec<TranslationResponse>,
    left_in_place: Vec<TreatedRevisionResponse>,
    register_entries: Vec<RegisterEntryResponse>,
}

impl CaseCheckResponse {
    fn new(case_reference: String, report: CaseReport) -> Self {
        Self {
            case_reference,
            article_hits: report
                .article_hits
                .into_iter()
                .map(|hit| ArticleHitResponse {
                    article_id: hit.article,
                    revision_id: hit.revision,
                    element_ids: hit.elements,
                })
                .collect(),
            article_hits_truncated: report.article_hits_truncated,
            profile_hits: report
                .profile_hits
                .into_iter()
                .map(|hit| ProfileHitResponse {
                    profile_id: hit.profile,
                    element_id: hit.element,
                })
                .collect(),
            renamed_hits: report
                .renamed_hits
                .into_iter()
                .map(|hit| RenamedHitResponse {
                    article_id: hit.article,
                    revision_id: hit.revision,
                    element_id: hit.element,
                })
                .collect(),
            translations: report
                .translations
                .into_iter()
                .map(|translation| TranslationResponse {
                    article_id: translation.article,
                    source_revision_id: translation.source_revision,
                })
                .collect(),
            left_in_place: report
                .left_in_place
                .into_iter()
                .map(|revision| TreatedRevisionResponse {
                    redaction_id: revision.redaction,
                    revision_id: revision.revision,
                    treatment: revision.treatment,
                })
                .collect(),
            register_entries: report
                .register
                .into_iter()
                .map(|entry| RegisterEntryResponse {
                    kind: entry.kind,
                    id: entry.id,
                    register: if entry.written { "written" } else { "pending" },
                })
                .collect(),
        }
    }
}

async fn check_case(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    Path(case_reference): Path<String>,
) -> Response {
    no_store(show_case_check(&state, session.user_id, case_reference).await)
}

async fn show_case_check(
    state: &AppState,
    actor: crate::accounts::IdentityId,
    case_reference: String,
) -> Result<Response, ApiError> {
    authorize(&state.db, actor, &[Permission::ContentRedact])
        .await
        .map_err(RedactionError::from)?;
    if !is_redaction_case_reference(&case_reference) {
        return Err(ApiError::NotFound);
    }
    let slot = state.document_reads.begin_analysis().await?;
    let db = state.db.clone();
    let reads = Arc::clone(&state.document_reads);
    let checked_reference = case_reference.clone();
    let report = tokio::spawn(async move {
        let _slot = slot;
        check_redaction_case(&db, &reads, &checked_reference).await
    })
    .await
    .map_err(ApiError::internal)?
    .map_err(|error| match error {
        CaseCheckError::InvalidCaseReference => ApiError::NotFound,
        CaseCheckError::Revisions(error) => error.into(),
        CaseCheckError::Database(error) => ApiError::internal(error),
    })?;
    if report.register.is_empty() {
        return Err(ApiError::NotFound);
    }
    Ok(Json(CaseCheckResponse::new(case_reference, report)).into_response())
}
