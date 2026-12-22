// SPDX-License-Identifier: AGPL-3.0-only

use std::{sync::Arc, time::Duration};

use axum::{
    Json, Router,
    body::Body,
    extract::{
        DefaultBodyLimit, Path, Query, State,
        rejection::{JsonRejection, QueryRejection},
    },
    handler::Handler,
    http::{
        HeaderMap, HeaderName, HeaderValue, StatusCode,
        header::{
            CACHE_CONTROL, CONTENT_LENGTH, CONTENT_SECURITY_POLICY, CONTENT_TYPE, ETAG,
            IF_NONE_MATCH, X_CONTENT_TYPE_OPTIONS,
        },
    },
    middleware,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{
    Attribution, AttributionChanges, AttributionError, AttributionUpdate, DeleteMediaError,
    FindMediaError, ImageFormat, Media, MediaId, MediaIdList, MediaResolution, MediaSearch,
    MediaState, MediaStatus, MediaVariant, MediaVisibility, OwnMediaFilter, PublicMediaCursor,
    ReleaseMediaError, ReleaseRequirementError, RemovalReason, RemoveMediaError, ResolvedMedia,
    UpdateAttributionError, UploadMediaError, VariantName, library,
    moderation::{self, ModeratedMediaFilter},
    service::{self, VariantLocation},
};
use crate::{
    accounts::{
        ContributorSession, CsrfProtectedSession, CurrentSession, IdentityId, private_json,
    },
    error::{ApiError, ErrorDetails},
    moderation::PageRequest,
    pagination::PageSize,
    state::AppState,
};

const PUBLIC_CACHE_CONTROL: HeaderValue = HeaderValue::from_static("public, max-age=60");
const NO_STORE: HeaderValue = HeaderValue::from_static("no-store");
const PRIVATE_NO_STORE: HeaderValue = HeaderValue::from_static("private, no-store");
const NOSNIFF: HeaderValue = HeaderValue::from_static("nosniff");
const VARIANT_CONTENT_SECURITY_POLICY: HeaderValue =
    HeaderValue::from_static("default-src 'none'; sandbox");
const CROSS_ORIGIN_RESOURCE_POLICY: HeaderName =
    HeaderName::from_static("cross-origin-resource-policy");
const CROSS_ORIGIN: HeaderValue = HeaderValue::from_static("cross-origin");
const SAME_ORIGIN: HeaderValue = HeaderValue::from_static("same-origin");
const UPLOADS_RETRY_AFTER: Duration = Duration::from_secs(5);

pub(crate) fn routes() -> Router<AppState> {
    let own_library = Router::new()
        .route("/api/v1/account/media", get(list_own_media))
        .route("/api/v1/account/media/resolve", get(resolve_own_media))
        .layer(middleware::map_response(forbid_storing_responses));
    Router::new()
        .route(
            "/api/v1/media",
            get(list_public_media).post(upload_media.layer(DefaultBodyLimit::disable())),
        )
        .route("/api/v1/media/resolve", get(resolve_public_media))
        .route("/api/v1/media/moderation", get(list_media_for_moderation))
        .route(
            "/api/v1/media/{media_id}",
            get(show_media).patch(update_media).delete(delete_media),
        )
        .route(
            "/api/v1/media/{media_id}/variants/{variant}",
            get(show_variant),
        )
        .route(
            "/api/v1/media/{media_id}/release",
            post(release_media).delete(withdraw_media_release),
        )
        .route("/api/v1/media/{media_id}/removal", post(remove_media))
        .merge(own_library)
}

#[derive(Serialize)]
struct MediaResponse {
    media: MediaView,
}

#[derive(Serialize)]
struct MediaView {
    #[serde(flatten)]
    media: Media,
    variants: Vec<VariantView>,
}

#[derive(Serialize)]
pub(crate) struct VariantView {
    name: VariantName,
    content_type: &'static str,
    width: u32,
    height: u32,
    byte_size: u64,
    url: String,
}

#[derive(Serialize)]
struct LibraryMediaView {
    id: MediaId,
    status: MediaStatus,
    visibility: MediaVisibility,
    content_type: Option<&'static str>,
    byte_size: u64,
    width: Option<u32>,
    height: Option<u32>,
    attribution: Attribution,
    failure: Option<String>,
    created_at: String,
    released_at: Option<String>,
    published_at: Option<String>,
    variants: Vec<VariantView>,
}

#[derive(Serialize)]
struct OwnMediaListResponse {
    media: Vec<LibraryMediaView>,
    next_cursor: Option<MediaId>,
}

#[derive(Serialize)]
struct PublicMediaListResponse {
    media: Vec<LibraryMediaView>,
    next_cursor: Option<PublicMediaCursor>,
}

#[derive(Serialize)]
struct ResolvedMediaListResponse {
    media: Vec<ResolvedMediaView>,
}

#[derive(Serialize)]
struct ResolvedMediaView {
    id: MediaId,
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    media: Option<LibraryMediaView>,
}

#[derive(Deserialize)]
struct OwnMediaQuery {
    status: Option<String>,
    visibility: Option<String>,
    q: Option<String>,
    cursor: Option<String>,
    limit: Option<String>,
}

#[derive(Deserialize)]
struct ModeratedMediaQuery {
    owner: Option<String>,
    status: Option<String>,
    visibility: Option<String>,
    cursor: Option<String>,
    limit: Option<String>,
}

#[derive(Deserialize)]
struct PublicMediaQuery {
    q: Option<String>,
    cursor: Option<String>,
    limit: Option<String>,
}

#[derive(Deserialize)]
struct ResolveMediaQuery {
    ids: Option<String>,
}

pub(crate) fn variant_views(id: MediaId, variants: Vec<MediaVariant>) -> Vec<VariantView> {
    variants
        .into_iter()
        .map(|variant| VariantView {
            url: format!("/api/v1/media/{id}/variants/{}", variant.name.as_str()),
            name: variant.name,
            content_type: variant.content_type,
            width: variant.width,
            height: variant.height,
            byte_size: variant.byte_size,
        })
        .collect()
}

impl From<Media> for MediaResponse {
    fn from(mut media: Media) -> Self {
        let variants = variant_views(media.id, std::mem::take(&mut media.variants));
        Self {
            media: MediaView { media, variants },
        }
    }
}

impl From<Media> for LibraryMediaView {
    fn from(media: Media) -> Self {
        Self {
            variants: variant_views(media.id, media.variants),
            id: media.id,
            status: media.status,
            visibility: media.visibility,
            content_type: media.content_type,
            byte_size: media.byte_size,
            width: media.width,
            height: media.height,
            attribution: media.attribution,
            failure: media.failure,
            created_at: media.created_at,
            released_at: media.released_at,
            published_at: media.published_at,
        }
    }
}

impl From<ResolvedMedia> for ResolvedMediaView {
    fn from(resolved: ResolvedMedia) -> Self {
        let (status, media) = match resolved.resolution {
            MediaResolution::Available(media) => ("available", Some((*media).into())),
            MediaResolution::Removed => ("removed", None),
            MediaResolution::Missing => ("missing", None),
        };
        Self {
            id: resolved.id,
            status,
            media,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateMediaRequest {
    description: Option<String>,
    creator: Option<String>,
    source_url: Option<String>,
    license: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RemoveMediaRequest {
    reason: RemovalReason,
    case_reference: Option<String>,
}

fn media_state(state: &AppState) -> Result<&Arc<MediaState>, ApiError> {
    state
        .media
        .as_ref()
        .ok_or_else(|| ApiError::ServiceUnavailable {
            code: "media_unavailable",
            message: "media storage is not configured on this server".to_owned(),
            retry_after: None,
        })
}

fn parse_media_id(value: &str) -> Result<MediaId, ApiError> {
    MediaId::parse(value).ok_or(ApiError::NotFound)
}

async fn upload_media(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    headers: HeaderMap,
    body: Body,
) -> Result<Response, ApiError> {
    let media = media_state(&state)?;
    let format = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(ImageFormat::from_content_type)
        .ok_or_else(|| {
            ApiError::unsupported_media_type(
                "unsupported_media_type",
                "uploads must be JPEG, PNG or WebP images",
            )
        })?;
    let declared_length = headers
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok());
    let uploaded = service::upload_media(
        &state.db,
        media,
        session.user_id,
        format,
        declared_length,
        body,
    )
    .await?;
    Ok((
        StatusCode::ACCEPTED,
        private_json(MediaResponse::from(uploaded)),
    )
        .into_response())
}

async fn show_media(
    State(state): State<AppState>,
    session: Option<CurrentSession>,
    Path(media_id): Path<String>,
) -> Response {
    let viewer = session.map(|CurrentSession(session)| session.user_id);
    let result = async {
        let id = parse_media_id(&media_id)?;
        Ok::<_, ApiError>(service::find_media(&state.db, id, viewer).await?)
    }
    .await;
    match result {
        Ok(media) => {
            let cache_control = if media.visibility == MediaVisibility::Public {
                PUBLIC_CACHE_CONTROL
            } else {
                PRIVATE_NO_STORE
            };
            (
                [(CACHE_CONTROL, cache_control)],
                Json(MediaResponse::from(media)),
            )
                .into_response()
        }
        Err(error) => without_caching(error),
    }
}

async fn update_media(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    Path(media_id): Path<String>,
    request: Result<Json<UpdateMediaRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    let id = parse_media_id(&media_id)?;
    let Json(request) = request.map_err(|rejection| {
        if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
            ApiError::PayloadTooLarge
        } else {
            ApiError::invalid_request(
                "invalid_request_body",
                "request body must be a JSON object with attribution fields",
            )
        }
    })?;
    let update = AttributionUpdate::parse(&AttributionChanges {
        description: request.description.as_deref(),
        creator: request.creator.as_deref(),
        source_url: request.source_url.as_deref(),
        license: request.license.as_deref(),
    })
    .map_err(reject_attribution)?;
    let media = service::update_media_attribution(&state.db, id, session.user_id, &update).await?;
    Ok(private_json(MediaResponse::from(media)))
}

async fn release_media(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    Path(media_id): Path<String>,
) -> Result<Response, ApiError> {
    let id = parse_media_id(&media_id)?;
    let media = service::release_media(&state.db, id, session.user_id).await?;
    Ok(private_json(MediaResponse::from(media)))
}

async fn withdraw_media_release(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    Path(media_id): Path<String>,
) -> Result<Response, ApiError> {
    let id = parse_media_id(&media_id)?;
    let media = service::withdraw_media_release(&state.db, id, session.user_id).await?;
    Ok(private_json(MediaResponse::from(media)))
}

async fn show_variant(
    State(state): State<AppState>,
    session: Option<CurrentSession>,
    Path((media_id, variant)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let viewer = session.map(|CurrentSession(session)| session.user_id);
    let result = async {
        let media = media_state(&state)?;
        let id = parse_media_id(&media_id)?;
        let name = VariantName::parse(&variant).ok_or(ApiError::NotFound)?;
        let location = service::find_variant(&state.db, id, name, viewer).await?;
        respond_with_variant(media, &location, &headers).await
    }
    .await;
    result.unwrap_or_else(without_caching)
}

async fn respond_with_variant(
    media: &MediaState,
    location: &VariantLocation,
    request_headers: &HeaderMap,
) -> Result<Response, ApiError> {
    let entity_tag = format!("\"{}\"", location.variant.checksum.to_hex());
    let (cache_control, resource_policy) = if location.public {
        (PUBLIC_CACHE_CONTROL, CROSS_ORIGIN)
    } else {
        (PRIVATE_NO_STORE, SAME_ORIGIN)
    };
    let entity_tag_header = HeaderValue::try_from(&entity_tag).map_err(ApiError::internal)?;
    let headers = [
        (CACHE_CONTROL, cache_control),
        (ETAG, entity_tag_header),
        (X_CONTENT_TYPE_OPTIONS, NOSNIFF),
        (CONTENT_SECURITY_POLICY, VARIANT_CONTENT_SECURITY_POLICY),
        (CROSS_ORIGIN_RESOURCE_POLICY, resource_policy),
    ];
    if matches_entity_tag(request_headers, &entity_tag) {
        return Ok((StatusCode::NOT_MODIFIED, headers).into_response());
    }
    let blob = media
        .storage
        .open_blob(location.blob)
        .await
        .map_err(ApiError::internal)?;
    let content = [
        (
            CONTENT_TYPE,
            HeaderValue::from_static(location.variant.content_type),
        ),
        (CONTENT_LENGTH, HeaderValue::from(blob.size)),
    ];
    Ok((headers, content, blob.body).into_response())
}

fn matches_entity_tag(request_headers: &HeaderMap, entity_tag: &str) -> bool {
    request_headers
        .get_all(IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(str::trim)
        .any(|candidate| {
            candidate == "*" || candidate.strip_prefix("W/").unwrap_or(candidate) == entity_tag
        })
}

async fn remove_media(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    Path(media_id): Path<String>,
    request: Result<Json<RemoveMediaRequest>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let id = parse_media_id(&media_id)?;
    let Json(request) = request.map_err(|_| {
        ApiError::invalid_request(
            "invalid_request_body",
            "request body must be a JSON object with a reason (copyright, illegal, privacy or other) and an optional case_reference",
        )
    })?;
    let Some(register) = &state.redaction_register else {
        return Err(crate::redactions::register_unavailable());
    };
    service::remove_media(
        &state.db,
        session.user_id,
        id,
        request.reason,
        request.case_reference.as_deref(),
    )
    .await?;
    if let Err(error) =
        crate::redactions::deliver_entries(&state.db, register, &[id.as_uuid()]).await
    {
        tracing::error!(%error, media_id = %id.as_uuid(), "takedown register delivery failed");
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn list_own_media(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    query: Result<Query<OwnMediaQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let Query(query) = parse_query(query)?;
    let filter = OwnMediaFilter {
        status: parse_status(query.status.as_deref())?,
        visibility: parse_visibility(query.visibility.as_deref())?,
        search: parse_search(query.q.as_deref())?,
    };
    let cursor = query
        .cursor
        .as_deref()
        .map(|cursor| {
            MediaId::parse(cursor).ok_or_else(|| {
                ApiError::invalid_request("invalid_cursor", "cursor must be a media identifier")
            })
        })
        .transpose()?;
    let page_size = parse_page_size(query.limit.as_deref())?;
    let page = library::list_own_media(&state.db, session.user_id, &filter, cursor, page_size)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(OwnMediaListResponse {
        media: page.media.into_iter().map(Into::into).collect(),
        next_cursor: page.next_cursor,
    })
    .into_response())
}

async fn list_media_for_moderation(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    query: Result<Query<ModeratedMediaQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let Query(query) = parse_query(query)?;
    let filter = ModeratedMediaFilter {
        owner: query
            .owner
            .as_deref()
            .map(|owner| {
                uuid::Uuid::try_parse(owner)
                    .map(IdentityId::from_uuid)
                    .map_err(|_| {
                        ApiError::invalid_request("invalid_query", "owner must be an identity id")
                    })
            })
            .transpose()?,
        status: parse_status(query.status.as_deref())?,
        visibility: parse_visibility(query.visibility.as_deref())?,
    };
    let page = PageRequest::parse(query.cursor.as_deref(), query.limit.as_deref())?;
    let media =
        moderation::list_media_for_moderation(&state.db, session.user_id, &filter, page).await?;
    Ok(private_json(media))
}

async fn list_public_media(
    State(state): State<AppState>,
    query: Result<Query<PublicMediaQuery>, QueryRejection>,
) -> Response {
    let result = async {
        let Query(query) = parse_query(query)?;
        let search = parse_search(query.q.as_deref())?;
        let cursor = query
            .cursor
            .as_deref()
            .map(PublicMediaCursor::parse)
            .transpose()
            .map_err(|error| ApiError::invalid_request("invalid_cursor", error))?;
        let page_size = parse_page_size(query.limit.as_deref())?;
        library::list_public_media(&state.db, search.as_ref(), cursor, page_size)
            .await
            .map_err(ApiError::internal)
    }
    .await;
    match result {
        Ok(page) => (
            [(CACHE_CONTROL, PUBLIC_CACHE_CONTROL)],
            Json(PublicMediaListResponse {
                media: page.media.into_iter().map(Into::into).collect(),
                next_cursor: page.next_cursor,
            }),
        )
            .into_response(),
        Err(error) => without_caching(error),
    }
}

async fn resolve_public_media(
    State(state): State<AppState>,
    query: Result<Query<ResolveMediaQuery>, QueryRejection>,
) -> Response {
    match resolve_for(&state, query, None).await {
        Ok(response) => ([(CACHE_CONTROL, PUBLIC_CACHE_CONTROL)], Json(response)).into_response(),
        Err(error) => without_caching(error),
    }
}

async fn resolve_own_media(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    query: Result<Query<ResolveMediaQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let response = resolve_for(&state, query, Some(session.user_id)).await?;
    Ok(Json(response).into_response())
}

async fn resolve_for(
    state: &AppState,
    query: Result<Query<ResolveMediaQuery>, QueryRejection>,
    viewer: Option<IdentityId>,
) -> Result<ResolvedMediaListResponse, ApiError> {
    let Query(query) = parse_query(query)?;
    let ids = MediaIdList::parse(query.ids.as_deref().unwrap_or_default())
        .map_err(|error| ApiError::invalid_request("invalid_media_ids", error))?;
    let resolved = library::resolve_media(&state.db, &ids, viewer)
        .await
        .map_err(ApiError::internal)?;
    Ok(ResolvedMediaListResponse {
        media: resolved.into_iter().map(Into::into).collect(),
    })
}

async fn delete_media(
    State(state): State<AppState>,
    CsrfProtectedSession(session): CsrfProtectedSession,
    Path(media_id): Path<String>,
) -> Response {
    let result = async {
        let id = parse_media_id(&media_id)?;
        library::delete_media(&state.db, session.user_id, id).await?;
        Ok::<_, ApiError>(StatusCode::NO_CONTENT)
    }
    .await;
    match result {
        Ok(status) => ([(CACHE_CONTROL, NO_STORE)], status).into_response(),
        Err(error) => without_caching(error),
    }
}

fn parse_query<T>(query: Result<Query<T>, QueryRejection>) -> Result<Query<T>, ApiError> {
    query.map_err(|_| {
        ApiError::invalid_request("invalid_query", "the query parameters are malformed")
    })
}

fn parse_status(status: Option<&str>) -> Result<Option<MediaStatus>, ApiError> {
    status
        .map(|status| {
            MediaStatus::parse(status).ok_or_else(|| {
                ApiError::invalid_request(
                    "invalid_status",
                    "status must be uploading, pending, processing, ready, failed or removed",
                )
            })
        })
        .transpose()
}

fn parse_visibility(visibility: Option<&str>) -> Result<Option<MediaVisibility>, ApiError> {
    visibility
        .map(|visibility| {
            MediaVisibility::parse(visibility).ok_or_else(|| {
                ApiError::invalid_request(
                    "invalid_visibility",
                    "visibility must be unpublished or public",
                )
            })
        })
        .transpose()
}

fn parse_search(query: Option<&str>) -> Result<Option<MediaSearch>, ApiError> {
    let Some(query) = query else {
        return Ok(None);
    };
    MediaSearch::parse(query).map_err(|error| ApiError::invalid_request("invalid_search", error))
}

fn parse_page_size(limit: Option<&str>) -> Result<PageSize, ApiError> {
    PageSize::parse(limit).map_err(|error| ApiError::invalid_request("invalid_limit", error))
}

async fn forbid_storing_responses(mut response: Response) -> Response {
    response.headers_mut().insert(CACHE_CONTROL, NO_STORE);
    response
}

fn without_caching(error: ApiError) -> Response {
    let mut response = error.into_response();
    response.headers_mut().insert(CACHE_CONTROL, NO_STORE);
    response
}

fn reject_attribution(error: AttributionError) -> ApiError {
    let field = match &error {
        AttributionError::TooLong { field, .. }
        | AttributionError::InvalidCharacters { field }
        | AttributionError::InvalidUrl { field } => *field,
        AttributionError::UnknownLicense => "license",
    };
    let mut details = ErrorDetails::new();
    details.insert("field".to_owned(), json!(field));
    ApiError::invalid_request_with_details("invalid_attribution", error, details)
}

impl From<UploadMediaError> for ApiError {
    fn from(error: UploadMediaError) -> Self {
        match error {
            UploadMediaError::TooLarge { .. } => Self::PayloadTooLarge,
            UploadMediaError::UnsupportedType => {
                Self::unsupported_media_type("unsupported_media_type", error)
            }
            UploadMediaError::QuotaExceeded(usage) => {
                let mut details = ErrorDetails::new();
                details.insert("used_bytes".to_owned(), json!(usage.used_bytes));
                details.insert("quota_bytes".to_owned(), json!(usage.quota_bytes));
                details.insert("items".to_owned(), json!(usage.items));
                details.insert("quota_items".to_owned(), json!(usage.quota_items));
                Self::conflict_with_details("media_quota_exceeded", error, details)
            }
            UploadMediaError::TooManyUploads => Self::RateLimited {
                retry_after: UPLOADS_RETRY_AFTER,
            },
            UploadMediaError::Busy => Self::ServiceBusy {
                retry_after: UPLOADS_RETRY_AFTER,
            },
            UploadMediaError::TimedOut => Self::RequestTimeout,
            UploadMediaError::InterruptedBody | UploadMediaError::Expired => {
                Self::invalid_request("upload_incomplete", error)
            }
            UploadMediaError::Storage(error) => Self::internal(error),
            UploadMediaError::Database(error) => Self::internal(error),
        }
    }
}

impl From<FindMediaError> for ApiError {
    fn from(error: FindMediaError) -> Self {
        match error {
            FindMediaError::NotFound => Self::NotFound,
            FindMediaError::Removed => Self::gone("media_removed", error),
            FindMediaError::Database(error) => Self::internal(error),
        }
    }
}

impl From<UpdateAttributionError> for ApiError {
    fn from(error: UpdateAttributionError) -> Self {
        match error {
            UpdateAttributionError::NotFound => Self::NotFound,
            UpdateAttributionError::Removed => Self::gone("media_removed", error),
            UpdateAttributionError::Published => Self::conflict("media_published", error),
            UpdateAttributionError::Released => Self::conflict("media_released", error),
            UpdateAttributionError::Database(error) => Self::internal(error),
        }
    }
}

impl From<ReleaseMediaError> for ApiError {
    fn from(error: ReleaseMediaError) -> Self {
        match error {
            ReleaseMediaError::NotFound => Self::NotFound,
            ReleaseMediaError::Removed => Self::gone("media_removed", error),
            ReleaseMediaError::NotReady => Self::conflict("media_not_ready", error),
            ReleaseMediaError::Published => Self::conflict("media_published", error),
            ReleaseMediaError::Requirement(ReleaseRequirementError::LicenseRequired) => {
                Self::conflict("media_license_required", error)
            }
            ReleaseMediaError::Requirement(ReleaseRequirementError::AttributionRequired {
                field,
            }) => {
                let mut details = ErrorDetails::new();
                details.insert("field".to_owned(), json!(field));
                Self::conflict_with_details("media_attribution_required", error, details)
            }
            ReleaseMediaError::Database(error) => Self::internal(error),
        }
    }
}

impl From<RemoveMediaError> for ApiError {
    fn from(error: RemoveMediaError) -> Self {
        match error {
            RemoveMediaError::PermissionDenied => Self::forbidden("permission_denied", error),
            RemoveMediaError::InvalidCaseReference => {
                Self::invalid_request("invalid_case_reference", error)
            }
            RemoveMediaError::NotFound => Self::NotFound,
            RemoveMediaError::Database(error) => Self::internal(error),
        }
    }
}

impl From<DeleteMediaError> for ApiError {
    fn from(error: DeleteMediaError) -> Self {
        match error {
            DeleteMediaError::NotFound => Self::NotFound,
            DeleteMediaError::Removed => Self::gone("media_removed", error),
            DeleteMediaError::Published => Self::conflict("media_published", error),
            DeleteMediaError::Processing => Self::conflict("media_processing", error),
            DeleteMediaError::InUse {
                ref drafts,
                profile_document,
            } => {
                let mut details = ErrorDetails::new();
                details.insert("draft_ids".to_owned(), json!(drafts));
                details.insert("profile_document".to_owned(), json!(profile_document));
                Self::conflict_with_details("media_in_use", error, details)
            }
            DeleteMediaError::Database(error) => Self::internal(error),
        }
    }
}
