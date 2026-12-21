// SPDX-License-Identifier: AGPL-3.0-only

use std::net::SocketAddr;

use axum::{
    Json, Router,
    extract::{
        ConnectInfo, Path, Query, State,
        rejection::{JsonRejection, QueryRejection},
    },
    http::{HeaderMap, HeaderValue, StatusCode, header::CACHE_CONTROL},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    models::{AffectedIds, CaseStatus, CaseView, EventView},
    service::{self, EventRequest, ReportError},
    validation::{ReportSubmission, is_case_reference},
};
use crate::{
    accounts::{CsrfProtectedSession, CurrentSession, private_json, record_client_request},
    error::{ApiError, ErrorDetails},
    pagination::PageSize,
    rate_limit::RateLimited,
    state::AppState,
};

const CONTACT_CACHE_CONTROL: HeaderValue = HeaderValue::from_static("public, max-age=300");

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/reports/contact", get(show_contact))
        .route("/api/v1/reports", get(list_cases).post(submit_report))
        .route("/api/v1/reports/{case_reference}", get(show_case))
        .route("/api/v1/reports/{case_reference}/events", post(add_event))
        .route(
            "/api/v1/reports/{case_reference}/case-file",
            delete(delete_case_file),
        )
}

impl From<ReportError> for ApiError {
    fn from(error: ReportError) -> Self {
        let with_field = |code: &'static str, field: &'static str| {
            let mut details = ErrorDetails::new();
            details.insert("field".to_owned(), field.into());
            ApiError::invalid_request_with_details(code, &error, details)
        };
        match &error {
            ReportError::Unavailable => ApiError::ServiceUnavailable {
                code: "reports_unavailable",
                message: error.to_string(),
                retry_after: None,
            },
            ReportError::InvalidReport(field) => with_field("invalid_report", field.name()),
            ReportError::InvalidEvent(field) => with_field("invalid_case_event", field),
            ReportError::NotFound => ApiError::NotFound,
            ReportError::InvalidAssignee => ApiError::invalid_request("invalid_assignee", &error),
            ReportError::InvalidTransition => ApiError::conflict("invalid_case_transition", &error),
            ReportError::CaseFileDeleted => ApiError::conflict("case_file_deleted", &error),
            ReportError::Permission(_) | ReportError::Seal(_) | ReportError::Database(_) => {
                match error {
                    ReportError::Permission(error) => error.into(),
                    error => ApiError::internal(error),
                }
            }
        }
    }
}

#[derive(Serialize)]
struct ContactResponse<'a> {
    email: Option<&'a str>,
    url: Option<&'a str>,
    form: bool,
}

async fn show_contact(State(state): State<AppState>) -> Response {
    let reports = &state.reports;
    let body = ContactResponse {
        email: reports.email.as_deref(),
        url: reports.url.as_deref(),
        form: reports.key.is_some(),
    };
    ([(CACHE_CONTROL, CONTACT_CACHE_CONTROL)], Json(body)).into_response()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SubmitReportRequest {
    category: String,
    target_url: String,
    description: String,
    contact_email: String,
}

#[derive(Serialize)]
struct SubmitReportResponse {
    case_reference: String,
}

fn read_json<T>(body: Result<Json<T>, JsonRejection>) -> Result<T, ApiError> {
    match body {
        Ok(Json(value)) => Ok(value),
        Err(JsonRejection::MissingJsonContentType(_)) => Err(ApiError::unsupported_media_type(
            "unsupported_media_type",
            "the request body must be application/json",
        )),
        Err(_) => Err(ApiError::invalid_request(
            "invalid_request_body",
            "the request body must be a valid JSON object with the documented fields",
        )),
    }
}

fn limited(limited: RateLimited) -> ApiError {
    ApiError::RateLimited {
        retry_after: limited.retry_after,
    }
}

async fn submit_report(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Json<SubmitReportRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    let reports = &state.reports;
    if !reports.origin.permits(&headers) {
        return Err(ApiError::forbidden(
            "origin_not_allowed",
            "requests from this origin are not allowed",
        ));
    }
    if reports.key.is_none() {
        return Err(ReportError::Unavailable.into());
    }
    record_client_request(
        &reports.client_limiter,
        &state.trusted_proxies,
        peer,
        &headers,
    )?;
    reports.global_limiter.record_key(()).map_err(limited)?;
    let request = read_json(body)?;
    let submission = ReportSubmission::parse(
        &request.category,
        &request.target_url,
        &request.description,
        &request.contact_email,
    )
    .map_err(ReportError::InvalidReport)?;

    let case_reference =
        service::submit_report(&state.db, reports.key.as_ref(), submission).await?;
    tracing::info!("report received");
    let mut response = private_json(SubmitReportResponse { case_reference });
    *response.status_mut() = StatusCode::CREATED;
    Ok(response)
}

#[derive(Deserialize)]
struct ListCasesQuery {
    status: Option<String>,
    cursor: Option<Uuid>,
    limit: Option<String>,
}

#[derive(Serialize)]
struct ListCasesResponse {
    cases: Vec<CaseView>,
    next_cursor: Option<Uuid>,
}

fn parse_query<T>(query: Result<Query<T>, QueryRejection>) -> Result<T, ApiError> {
    query.map(|Query(query)| query).map_err(|_| {
        ApiError::invalid_request("invalid_query", "the query parameters are malformed")
    })
}

async fn list_cases(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    query: Result<Query<ListCasesQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let query = parse_query(query)?;
    let invalid_status = || {
        ApiError::invalid_request(
            "invalid_query",
            "status must be received, acknowledged, in_review, decided or closed",
        )
    };
    let status = query
        .status
        .as_deref()
        .map(|status| CaseStatus::parse(status).map(CaseStatus::as_str))
        .map(|status| status.ok_or_else(invalid_status))
        .transpose()?;
    let page_size = PageSize::parse(query.limit.as_deref())
        .map_err(|error| ApiError::invalid_request("invalid_query", error))?;

    let page =
        service::list_cases(&state.db, session.user_id, status, query.cursor, page_size).await?;
    Ok(private_json(ListCasesResponse {
        cases: page.cases,
        next_cursor: page.next_cursor,
    }))
}

fn require_case_reference(case_reference: &str) -> Result<(), ApiError> {
    if is_case_reference(case_reference) {
        Ok(())
    } else {
        Err(ApiError::NotFound)
    }
}

async fn show_case(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    Path(case_reference): Path<String>,
) -> Result<Response, ApiError> {
    require_case_reference(&case_reference)?;
    let detail = service::show_case(
        &state.db,
        state.reports.key.as_ref(),
        session.user_id,
        &case_reference,
    )
    .await?;
    Ok(private_json(detail))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddEventRequest {
    kind: String,
    note: Option<String>,
    urgency: Option<String>,
    decision: Option<String>,
    assigned_to: Option<String>,
    affected: Option<AffectedIds>,
}

#[derive(Serialize)]
struct AddEventResponse {
    case: CaseView,
    event: EventView,
}

async fn add_event(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    Path(case_reference): Path<String>,
    body: Result<Json<AddEventRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    require_case_reference(&case_reference)?;
    let request = read_json(body)?;
    let (case, event) = service::add_event(
        &state.db,
        state.reports.key.as_ref(),
        session.user_id,
        &case_reference,
        &EventRequest {
            kind: request.kind,
            note: request.note,
            urgency: request.urgency,
            decision: request.decision,
            assigned_to: request.assigned_to,
            affected: request.affected,
        },
    )
    .await?;
    let mut response = private_json(AddEventResponse { case, event });
    *response.status_mut() = StatusCode::CREATED;
    Ok(response)
}

async fn delete_case_file(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    Path(case_reference): Path<String>,
) -> Result<Response, ApiError> {
    require_case_reference(&case_reference)?;
    service::delete_case_file(&state.db, session.user_id, &case_reference).await?;
    Ok((
        StatusCode::NO_CONTENT,
        [(CACHE_CONTROL, HeaderValue::from_static("no-store"))],
    )
        .into_response())
}
