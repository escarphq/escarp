// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    Json, Router,
    extract::{Path, State, rejection::JsonRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, put},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    audit_log::show_audit_log,
    catalog::{Permission, PermissionSet},
    identity_search::{show_identity, show_matching_identities},
    models::{Role, RoleId, RoleName, RoleReference},
    service::{
        RoleError, assign_role, create_role, delete_role, find_account_permissions,
        grant_role_permission, list_identity_roles, list_roles, rename_role,
        revoke_role_permission, show_role, unassign_role,
    },
};
use crate::{
    accounts::{ContributorSession, CurrentSession, private_json},
    error::ApiError,
    state::AppState,
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/permissions", get(show_permission_catalog))
        .route("/api/v1/account/permissions", get(show_account_permissions))
        .route("/api/v1/roles", get(show_roles).post(add_role))
        .route(
            "/api/v1/roles/{role_id}",
            get(show_one_role).patch(update_role).delete(remove_role),
        )
        .route(
            "/api/v1/roles/{role_id}/permissions/{permission}",
            put(add_role_permission).delete(remove_role_permission),
        )
        .route("/api/v1/identities", get(show_matching_identities))
        .route("/api/v1/identities/{identity_id}", get(show_identity))
        .route(
            "/api/v1/identities/{identity_id}/roles",
            get(show_identity_roles),
        )
        .route(
            "/api/v1/identities/{identity_id}/roles/{role_id}",
            put(add_role_assignment).delete(remove_role_assignment),
        )
        .route("/api/v1/audit-log", get(show_audit_log))
}

impl From<RoleError> for ApiError {
    fn from(error: RoleError) -> Self {
        match error {
            RoleError::PermissionDenied => ApiError::forbidden("permission_denied", error),
            RoleError::RoleNotFound
            | RoleError::IdentityNotFound
            | RoleError::AssignmentNotFound => ApiError::NotFound,
            RoleError::IdentityNotEligible => ApiError::conflict("identity_not_eligible", error),
            RoleError::NameTaken => ApiError::conflict("role_name_taken", error),
            RoleError::RoleLimitReached => ApiError::conflict("role_limit_reached", error),
            RoleError::LastAdministrator => ApiError::conflict("last_administrator", error),
            RoleError::Database(error) => ApiError::internal(error),
        }
    }
}

#[derive(Serialize)]
struct PermissionDescription {
    key: &'static str,
    description: &'static str,
}

#[derive(Serialize)]
struct PermissionCatalogResponse {
    permissions: Vec<PermissionDescription>,
}

async fn show_permission_catalog(CurrentSession(_): CurrentSession) -> Response {
    let permissions = Permission::ALL
        .into_iter()
        .map(|permission| PermissionDescription {
            key: permission.key(),
            description: permission.description(),
        })
        .collect();
    private_json(PermissionCatalogResponse { permissions })
}

#[derive(Serialize)]
struct AccountPermissionsResponse {
    roles: Vec<RoleReference>,
    permissions: PermissionSet,
}

async fn show_account_permissions(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
) -> Result<Response, ApiError> {
    let account = find_account_permissions(&state.db, session.user_id)
        .await
        .map_err(ApiError::internal)?;
    Ok(private_json(AccountPermissionsResponse {
        roles: account.roles,
        permissions: account.permissions,
    }))
}

#[derive(Serialize)]
struct RolesResponse {
    roles: Vec<Role>,
}

#[derive(Serialize)]
struct RoleResponse {
    role: Role,
}

async fn show_roles(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
) -> Result<Response, ApiError> {
    let roles = list_roles(&state.db, session.user_id).await?;
    Ok(private_json(RolesResponse { roles }))
}

async fn show_one_role(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    Path(role_id): Path<String>,
) -> Result<Response, ApiError> {
    let role_id = parse_role_id(&role_id)?;
    let role = show_role(&state.db, session.user_id, role_id).await?;
    Ok(private_json(RoleResponse { role }))
}

#[derive(Deserialize)]
struct CreateRoleRequest {
    name: String,
    #[serde(default)]
    permissions: Vec<String>,
}

async fn add_role(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    body: Result<Json<CreateRoleRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(request) = body.map_err(|_| {
        ApiError::invalid_request(
            "invalid_request_body",
            "request body must be a JSON object with a name and optional permissions",
        )
    })?;
    let name = parse_role_name(&request.name)?;
    let permissions = request
        .permissions
        .iter()
        .map(|key| {
            Permission::parse(key).ok_or_else(|| {
                ApiError::invalid_request(
                    "unknown_permission",
                    format!("`{key}` is not a known permission"),
                )
            })
        })
        .collect::<Result<PermissionSet, ApiError>>()?;

    let role = create_role(&state.db, session.user_id, name, permissions).await?;
    Ok((StatusCode::CREATED, private_json(RoleResponse { role })).into_response())
}

#[derive(Deserialize)]
struct UpdateRoleRequest {
    name: String,
}

async fn update_role(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    Path(role_id): Path<String>,
    body: Result<Json<UpdateRoleRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    let role_id = parse_role_id(&role_id)?;
    let Json(request) = body.map_err(|_| {
        ApiError::invalid_request(
            "invalid_request_body",
            "request body must be a JSON object with a name",
        )
    })?;
    let name = parse_role_name(&request.name)?;

    let role = rename_role(&state.db, session.user_id, role_id, name).await?;
    Ok(private_json(RoleResponse { role }))
}

async fn remove_role(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    Path(role_id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let role_id = parse_role_id(&role_id)?;
    delete_role(&state.db, session.user_id, role_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn add_role_permission(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    Path((role_id, permission)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let role_id = parse_role_id(&role_id)?;
    let permission = Permission::parse(&permission).ok_or(ApiError::NotFound)?;
    grant_role_permission(&state.db, session.user_id, role_id, permission).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove_role_permission(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    Path((role_id, permission)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let role_id = parse_role_id(&role_id)?;
    let permission = Permission::parse(&permission).ok_or(ApiError::NotFound)?;
    revoke_role_permission(&state.db, session.user_id, role_id, permission).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
struct IdentityRolesResponse {
    roles: Vec<RoleReference>,
}

async fn show_identity_roles(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    Path(identity_id): Path<String>,
) -> Result<Response, ApiError> {
    let identity_id = parse_identity_id(&identity_id)?;
    let roles = list_identity_roles(&state.db, session.user_id, identity_id).await?;
    Ok(private_json(IdentityRolesResponse { roles }))
}

async fn add_role_assignment(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    Path((identity_id, role_id)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let identity_id = parse_identity_id(&identity_id)?;
    let role_id = parse_role_id(&role_id)?;
    assign_role(&state.db, session.user_id, identity_id, role_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn remove_role_assignment(
    State(state): State<AppState>,
    ContributorSession(session): ContributorSession,
    Path((identity_id, role_id)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let identity_id = parse_identity_id(&identity_id)?;
    let role_id = parse_role_id(&role_id)?;
    unassign_role(&state.db, session.user_id, identity_id, role_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn parse_role_id(input: &str) -> Result<RoleId, ApiError> {
    RoleId::parse(input).ok_or(ApiError::NotFound)
}

fn parse_identity_id(input: &str) -> Result<Uuid, ApiError> {
    Uuid::parse_str(input).map_err(|_| ApiError::NotFound)
}

fn parse_role_name(input: &str) -> Result<RoleName, ApiError> {
    RoleName::parse(input).map_err(|error| ApiError::invalid_request("invalid_role_name", error))
}
