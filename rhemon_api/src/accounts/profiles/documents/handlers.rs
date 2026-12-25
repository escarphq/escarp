// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Json, Router,
    extract::{
        Path, Query, State,
        rejection::{JsonRejection, QueryRejection},
    },
    http::{HeaderMap, HeaderValue, StatusCode, header::CACHE_CONTROL},
    middleware,
    response::{IntoResponse, Response},
    routing::{get, put},
};
use rhemon_core::document::Document;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    ProfileDocument, ProfileDocumentVisibility, ProfileRevisionId, delete_profile_document,
    read_own_profile_document, read_public_profile_document, set_profile_document_visibility,
};
use crate::{
    accounts::{CsrfProtectedSession, CurrentSession, Username, private_json},
    articles::RedactionGeneration,
    caching::respond_with_public_json,
    content_language::ContentLanguage,
    error::ApiError,
    licences::{ConsentStatus, LicenceReference, profile_consent_status},
    state::AppState,
};

const NO_STORE: HeaderValue = HeaderValue::from_static("no-store");

pub(crate) fn routes() -> Router<AppState> {
    let own_document = Router::new()
        .route(
            "/api/v1/account/profile/document",
            get(show_own_document).delete(delete_own_document),
        )
        .route(
            "/api/v1/account/profile/document/visibility",
            put(change_own_document_visibility),
        )
        .layer(middleware::map_response(forbid_storing_responses));
    Router::new()
        .route(
            "/api/v1/users/{username}/document",
            get(show_public_document),
        )
        .merge(own_document)
}

async fn forbid_storing_responses(mut response: Response) -> Response {
    response.headers_mut().insert(CACHE_CONTROL, NO_STORE);
    response
}

#[derive(Serialize)]
struct ProfileDocumentResponse<'a> {
    profile_document: Option<ProfileDocumentBody<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    licence_consent: Option<&'a ConsentStatus>,
}

#[derive(Serialize)]
struct ProfileDocumentBody<'a> {
    revision_id: ProfileRevisionId,
    published_at: &'a str,
    language: ContentLanguage,
    #[serde(skip_serializing_if = "Option::is_none")]
    visibility: Option<ProfileDocumentVisibility>,
    licence: Option<&'a LicenceReference>,
    #[serde(skip_serializing_if = "Option::is_none")]
    redaction_generation: Option<RedactionGeneration>,
    document: &'a Document,
}

impl<'a> ProfileDocumentBody<'a> {
    fn public(document: &'a ProfileDocument) -> Self {
        Self {
            revision_id: document.revision_id,
            published_at: &document.published_at,
            language: document.language,
            visibility: None,
            licence: document.licence.as_ref(),
            redaction_generation: None,
            document: &document.document,
        }
    }

    fn own(document: &'a ProfileDocument) -> Self {
        Self {
            visibility: Some(document.visibility),
            redaction_generation: document.redaction_generation,
            ..Self::public(document)
        }
    }
}

#[derive(Deserialize)]
struct RevisionQuery {
    revision_id: Uuid,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VisibilityRequest {
    visibility: ProfileDocumentVisibility,
}

pub(crate) fn respond_with_own_document(
    document: Option<&ProfileDocument>,
    licence_consent: &ConsentStatus,
) -> Response {
    private_json(ProfileDocumentResponse {
        profile_document: document.map(ProfileDocumentBody::own),
        licence_consent: Some(licence_consent),
    })
}

async fn show_public_document(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(username): Path<String>,
) -> Result<Response, ApiError> {
    let username = Username::parse(&username).map_err(|_| ApiError::NotFound)?;
    let (document, _read) =
        read_public_profile_document(&state.db, &state.document_reads, &username)
            .await?
            .ok_or(ApiError::NotFound)?;
    respond_with_public_json(
        &headers,
        &ProfileDocumentResponse {
            profile_document: Some(ProfileDocumentBody::public(&document)),
            licence_consent: None,
        },
    )
}

async fn show_own_document(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
) -> Result<Response, ApiError> {
    let read = read_own_profile_document(&state.db, &state.document_reads, session.user_id).await?;
    let licence_consent = profile_consent_status(&state.db, session.user_id.as_uuid())
        .await
        .map_err(ApiError::internal)?;
    Ok(respond_with_own_document(
        read.as_ref().map(|(document, _)| document),
        &licence_consent,
    ))
}

async fn change_own_document_visibility(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    body: Result<Json<VisibilityRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    state.auth.record_account_update(session.user_id)?;
    let Json(request) = body.map_err(|_| {
        ApiError::invalid_request(
            "invalid_request_body",
            "request body must be a JSON object with visibility, which is public or private",
        )
    })?;

    set_profile_document_visibility(&state.db, session.user_id, request.visibility).await?;
    tracing::info!(
        identity_id = %session.user_id.as_uuid(),
        visibility = ?request.visibility,
        "profile document visibility changed"
    );
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn delete_own_document(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    query: Result<Query<RevisionQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    state.auth.record_account_update(session.user_id)?;
    let Query(query) = query.map_err(|_| {
        ApiError::invalid_request(
            "invalid_query",
            "revision_id must be the identifier of the current profile document",
        )
    })?;

    delete_profile_document(
        &state.db,
        session.user_id,
        ProfileRevisionId::from(query.revision_id),
    )
    .await?;
    tracing::info!(identity_id = %session.user_id.as_uuid(), "profile document deleted");
    Ok(StatusCode::NO_CONTENT.into_response())
}
