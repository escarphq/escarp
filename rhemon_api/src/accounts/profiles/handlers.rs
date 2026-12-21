// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Json, Router,
    extract::{Path, State, rejection::JsonRejection},
    http::HeaderMap,
    response::Response,
    routing::get,
};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::json;
use uuid::Uuid;

use super::{
    Biography, DisplayName, documents,
    models::{OwnProfile, PublicUser},
    service::{
        ProfileChanges, UpdateProfileError, find_own_profile, find_public_user, update_own_profile,
    },
};
use crate::{
    accounts::{ContributorSession, CurrentSession, Username, private_json},
    caching::respond_with_public_json,
    error::{ApiError, ErrorDetails},
    media::{MediaId, reject_unavailable_media, reject_unready_media, reject_unreleased_media},
    state::AppState,
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/account/profile",
            get(show_own_profile).patch(edit_own_profile),
        )
        .route("/api/v1/users/{username}", get(show_public_user))
        .merge(documents::routes())
}

#[derive(Serialize)]
struct OwnProfileResponse {
    profile: OwnProfile,
}

fn missing_account() -> ApiError {
    ApiError::unauthenticated("unauthenticated", "a valid session is required")
}

async fn show_own_profile(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
) -> Result<Response, ApiError> {
    let profile = find_own_profile(&state.db, session.user_id)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(missing_account)?;
    Ok(private_json(OwnProfileResponse { profile }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileUpdateRequest {
    version: i64,
    display_name: Option<String>,
    biography: Option<String>,
    #[serde(default, deserialize_with = "deserialize_present")]
    avatar_media_id: Option<Option<Uuid>>,
}

fn deserialize_present<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Option<Uuid>>, D::Error> {
    Option::deserialize(deserializer).map(Some)
}

impl From<UpdateProfileError> for ApiError {
    fn from(error: UpdateProfileError) -> Self {
        match error {
            UpdateProfileError::NotFound => missing_account(),
            UpdateProfileError::StaleVersion { current } => {
                let mut details = ErrorDetails::new();
                details.insert("current_version".to_owned(), json!(current));
                Self::conflict_with_details("profile_conflict", error, details)
            }
            UpdateProfileError::UnavailableMedia(media) => reject_unavailable_media(&error, media),
            UpdateProfileError::MediaNotReady(media) => reject_unready_media(&error, media),
            UpdateProfileError::MediaNotReleased(media) => reject_unreleased_media(&error, media),
            UpdateProfileError::AccountRestricted(restricted) => restricted.into(),
            UpdateProfileError::Database(error) => Self::internal(error),
        }
    }
}

fn parse_changes(request: &ProfileUpdateRequest) -> Result<ProfileChanges, ApiError> {
    let display_name = request
        .display_name
        .as_deref()
        .map(DisplayName::parse)
        .transpose()
        .map_err(|error| ApiError::invalid_request("invalid_display_name", error))?;
    let biography = request
        .biography
        .as_deref()
        .map(Biography::parse)
        .transpose()
        .map_err(|error| ApiError::invalid_request("invalid_biography", error))?;
    Ok(ProfileChanges {
        display_name,
        biography,
        avatar: request
            .avatar_media_id
            .map(|avatar| avatar.map(MediaId::from)),
    })
}

async fn edit_own_profile(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    body: Result<Json<ProfileUpdateRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    state.auth.record_account_update(session.user_id)?;
    let invalid_body = || {
        ApiError::invalid_request(
            "invalid_request_body",
            "request body must be a JSON object with version and at least one of display_name, \
             biography and avatar_media_id",
        )
    };
    let Json(request) = body.map_err(|_| invalid_body())?;
    if request.version <= 0 {
        return Err(ApiError::invalid_request(
            "invalid_version",
            "version must be a positive integer",
        ));
    }
    if request.display_name.is_none()
        && request.biography.is_none()
        && request.avatar_media_id.is_none()
    {
        return Err(invalid_body());
    }
    let changes = parse_changes(&request)?;

    let profile = update_own_profile(&state.db, session.user_id, request.version, &changes).await?;
    tracing::info!(identity_id = %session.user_id.as_uuid(), "profile updated");
    Ok(private_json(OwnProfileResponse { profile }))
}

#[derive(Serialize)]
struct PublicUserResponse {
    user: PublicUser,
}

async fn show_public_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(username): Path<String>,
) -> Result<Response, ApiError> {
    let username = Username::parse(&username).map_err(|_| ApiError::NotFound)?;
    let user = find_public_user(&state.db, &username)
        .await
        .map_err(ApiError::internal)?
        .ok_or(ApiError::NotFound)?;
    respond_with_public_json(&headers, &PublicUserResponse { user })
}
