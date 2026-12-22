// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Router,
    extract::{
        Path, Query, State,
        rejection::{PathRejection, QueryRejection},
    },
    http::HeaderMap,
    response::Response,
    routing::get,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    BotFilter, Change, ChangeDetails, ChangeFilter, ChangeId, ChangeKind, ChangeKindFilter,
    ChangePage, ChangedRevision, list_changes, list_contributions,
};
use crate::{
    accounts::{IdentityId, IdentityKind, Username},
    articles::{
        ArticleReference, PageSize,
        handlers::{parse_page_query, parse_page_size},
    },
    caching::respond_with_public_json,
    content_language::parse_language_filter,
    error::ApiError,
    state::AppState,
};

pub(in crate::articles) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/changes", get(show_changes))
        .route(
            "/api/v1/users/{username}/contributions",
            get(show_contributions),
        )
}

#[derive(Deserialize)]
struct ChangeListQuery {
    kind: Option<String>,
    language: Option<String>,
    bots: Option<String>,
    cursor: Option<String>,
    limit: Option<String>,
}

struct ChangeListRequest {
    filter: ChangeFilter,
    before: Option<ChangeId>,
    page_size: PageSize,
}

fn parse_change_list_query(
    query: Result<Query<ChangeListQuery>, QueryRejection>,
) -> Result<ChangeListRequest, ApiError> {
    let Query(query) = parse_page_query(query)?;
    let kinds = query
        .kind
        .as_deref()
        .map(ChangeKindFilter::parse)
        .transpose()
        .map_err(|error| ApiError::invalid_request("invalid_query", error))?
        .unwrap_or_default();
    let bots = query
        .bots
        .as_deref()
        .map(BotFilter::parse)
        .transpose()
        .map_err(|error| ApiError::invalid_request("invalid_query", error))?
        .unwrap_or_default();
    let language = parse_language_filter(query.language.as_deref())?;
    let before = query
        .cursor
        .map(|cursor| Uuid::try_parse(&cursor).map(ChangeId::from))
        .transpose()
        .map_err(|_| {
            ApiError::invalid_request(
                "invalid_cursor",
                "cursor must be a value returned as next_cursor",
            )
        })?;
    let page_size = parse_page_size(query.limit.as_deref())?;
    Ok(ChangeListRequest {
        filter: ChangeFilter {
            kinds,
            language,
            bots,
        },
        before,
        page_size,
    })
}

#[derive(Serialize)]
struct ChangeActorResponse<'a> {
    id: IdentityId,
    username: &'a str,
    kind: IdentityKind,
}

#[derive(Serialize)]
struct ChangeResponse<'a> {
    id: ChangeId,
    kind: ChangeKind,
    created_at: &'a str,
    article: &'a ArticleReference,
    actor: Option<ChangeActorResponse<'a>>,
    revision: Option<&'a ChangedRevision>,
    details: Option<&'a ChangeDetails>,
}

impl<'a> From<&'a Change> for ChangeResponse<'a> {
    fn from(change: &'a Change) -> Self {
        Self {
            id: change.id,
            kind: change.kind,
            created_at: &change.created_at,
            article: &change.article,
            actor: change
                .actor_id
                .zip(change.actor_username.as_deref())
                .zip(change.actor_kind)
                .map(|((id, username), kind)| ChangeActorResponse { id, username, kind }),
            revision: change.revision.as_ref(),
            details: change.details.as_ref(),
        }
    }
}

#[derive(Serialize)]
struct ChangeListResponse<'a> {
    changes: Vec<ChangeResponse<'a>>,
    next_cursor: Option<ChangeId>,
}

impl<'a> From<&'a ChangePage> for ChangeListResponse<'a> {
    fn from(page: &'a ChangePage) -> Self {
        Self {
            changes: page.changes.iter().map(ChangeResponse::from).collect(),
            next_cursor: page.next_cursor,
        }
    }
}

async fn show_changes(
    State(state): State<AppState>,
    query: Result<Query<ChangeListQuery>, QueryRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let request = parse_change_list_query(query)?;
    let page = list_changes(
        &state.db,
        &request.filter,
        request.before,
        request.page_size,
    )
    .await
    .map_err(ApiError::internal)?;
    respond_with_public_json(&headers, &ChangeListResponse::from(&page))
}

async fn show_contributions(
    State(state): State<AppState>,
    username: Result<Path<String>, PathRejection>,
    query: Result<Query<ChangeListQuery>, QueryRejection>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let Path(username) = username.map_err(|_| ApiError::NotFound)?;
    let username = Username::parse(&username).map_err(|_| ApiError::NotFound)?;
    let request = parse_change_list_query(query)?;
    let page = list_contributions(
        &state.db,
        &username,
        &request.filter,
        request.before,
        request.page_size,
    )
    .await
    .map_err(ApiError::internal)?
    .ok_or(ApiError::NotFound)?;
    respond_with_public_json(&headers, &ChangeListResponse::from(&page))
}
