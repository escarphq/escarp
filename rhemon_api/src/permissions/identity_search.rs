// SPDX-License-Identifier: AGPL-3.0-only

use axum::{
    extract::{Query, State, rejection::QueryRejection},
    response::Response,
};
use serde::{Deserialize, Serialize};

use super::{
    catalog::Permission,
    models::FoundIdentity,
    repository,
    service::{self, RoleError},
};
use crate::{
    accounts::{CurrentSession, private_json},
    error::ApiError,
    pagination::PageSize,
    state::AppState,
};

const SEARCH_PERMISSIONS: [Permission; 4] = [
    Permission::AccountsAdmit,
    Permission::AccountsRestrict,
    Permission::ReportsManage,
    Permission::RolesAssign,
];
const HOLDER_SEARCH_PERMISSIONS: [Permission; 2] =
    [Permission::ReportsManage, Permission::RolesAssign];
const ASSIGNABLE_PERMISSION: Permission = Permission::ReportsManage;
const MAX_QUERY_CHARACTERS: usize = 32;

#[derive(Deserialize)]
pub(super) struct IdentitySearchQuery {
    query: Option<String>,
    permission: Option<String>,
    limit: Option<String>,
}

#[derive(Serialize)]
struct IdentitySearchResponse {
    identities: Vec<FoundIdentity>,
}

pub(super) async fn show_matching_identities(
    State(state): State<AppState>,
    CurrentSession(session): CurrentSession,
    query: Result<Query<IdentitySearchQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let permissions =
        service::authorized_permissions(&state.db, session.user_id, &SEARCH_PERMISSIONS).await?;
    let invalid_query = |message: &str| ApiError::invalid_request("invalid_query", message);
    let Query(query) = query.map_err(|_| invalid_query("the query parameters are malformed"))?;
    let page_size = PageSize::parse(query.limit.as_deref())
        .map_err(|error| ApiError::invalid_request("invalid_query", error))?;
    let holder_of = query
        .permission
        .as_deref()
        .map(|key| {
            Permission::parse(key)
                .filter(|permission| *permission == ASSIGNABLE_PERMISSION)
                .ok_or_else(|| invalid_query("permission must be reports.manage"))
        })
        .transpose()?;
    if holder_of.is_some()
        && !HOLDER_SEARCH_PERMISSIONS
            .iter()
            .any(|permission| permissions.contains(*permission))
    {
        return Err(RoleError::PermissionDenied.into());
    }
    let requested_prefix = query.query.as_deref().map(str::trim);
    let prefix = match requested_prefix.filter(|prefix| !prefix.is_empty()) {
        Some(prefix) => parse_prefix(prefix)
            .ok_or_else(|| invalid_query("query must have at most 32 characters"))?,
        None if holder_of.is_some() => String::new(),
        None => return Err(invalid_query("query is required without a permission")),
    };

    let mut identities = repository::find_identities_by_prefix(
        &state.db,
        &prefix,
        holder_of,
        i64::from(page_size.get()),
    )
    .await
    .map_err(ApiError::internal)?;
    if !permissions.contains(Permission::AccountsRestrict) {
        for identity in &mut identities {
            identity.restricted = None;
        }
    }
    Ok(private_json(IdentitySearchResponse { identities }))
}

fn parse_prefix(input: &str) -> Option<String> {
    let prefix = input.to_lowercase();
    let is_valid =
        prefix.chars().count() <= MAX_QUERY_CHARACTERS && !prefix.chars().any(char::is_control);
    is_valid.then_some(prefix)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_bounds_the_prefix() {
        assert_eq!(parse_prefix("Jane_"), Some("jane_".to_owned()));
        assert_eq!(parse_prefix("%"), Some("%".to_owned()));
        assert_eq!(parse_prefix(&"a".repeat(32)), Some("a".repeat(32)));
        for input in ["a\0b", &"a".repeat(33)] {
            assert_eq!(parse_prefix(input), None, "{input:?}");
        }
    }
}
