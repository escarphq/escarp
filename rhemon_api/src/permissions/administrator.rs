// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::json;
use sqlx::PgPool;

use super::{
    catalog::Permission,
    models::{RoleId, RoleName},
    repository::{self, WriteRoleError},
};
use crate::{
    accounts::{Username, find_verified_user_by_username, is_restricted},
    audit::{AuditEvent, record_audit_event},
};

#[derive(Debug)]
pub struct AdministratorGrant {
    pub role_id: RoleId,
    pub role_created: bool,
    pub added_permissions: Vec<Permission>,
    pub newly_assigned: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum GrantAdministratorError {
    #[error("no verified account has this username")]
    UnknownAccount,
    #[error("the account is restricted; lift the restriction before granting")]
    AccountRestricted,
    #[error("the administrator role name is taken")]
    RoleNameTaken,
    #[error(
        "the existing Administrator role lacks permissions and is held by other identities; \
         review it before granting"
    )]
    SharedIncompleteRole,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<WriteRoleError> for GrantAdministratorError {
    fn from(error: WriteRoleError) -> Self {
        match error {
            WriteRoleError::NameTaken => Self::RoleNameTaken,
            WriteRoleError::Database(error) => Self::Database(error),
        }
    }
}

pub async fn grant_administrator(
    pool: &PgPool,
    username: &str,
) -> Result<AdministratorGrant, GrantAdministratorError> {
    let username =
        Username::parse(username).map_err(|_| GrantAdministratorError::UnknownAccount)?;
    let role_name = RoleName::administrator();

    let mut transaction = pool.begin().await?;
    repository::lock_role_changes(&mut transaction).await?;
    let user_id = find_verified_user_by_username(&mut *transaction, &username)
        .await?
        .ok_or(GrantAdministratorError::UnknownAccount)?;
    if is_restricted(&mut *transaction, user_id).await? {
        return Err(GrantAdministratorError::AccountRestricted);
    }

    let existing = repository::find_role_by_name(&mut transaction, &role_name).await?;
    let role_created = existing.is_none();
    let (role_id, held) = match existing {
        Some(role) => (role.id, role.permissions),
        None => {
            let id = RoleId::generate();
            repository::insert_role(&mut transaction, id, &role_name).await?;
            (id, Default::default())
        }
    };

    let missing = Permission::ALL
        .into_iter()
        .any(|permission| !held.contains(permission));
    if !role_created
        && missing
        && repository::role_has_other_holders(&mut transaction, role_id, user_id).await?
    {
        return Err(GrantAdministratorError::SharedIncompleteRole);
    }

    let mut added_permissions = Vec::new();
    for permission in Permission::ALL {
        if !held.contains(permission)
            && repository::insert_role_permission(&mut transaction, role_id, permission).await?
        {
            added_permissions.push(permission);
        }
    }
    let newly_assigned =
        repository::insert_role_assignment(&mut transaction, user_id, role_id, None).await?;

    record_audit_event(
        &mut transaction,
        AuditEvent {
            actor: None,
            action: "administrator.granted",
            target_type: "identity",
            target_id: user_id.as_uuid(),
            details: json!({
                "source": "command_line",
                "role_id": role_id,
                "role_created": role_created,
                "added_permissions": added_permissions,
                "newly_assigned": newly_assigned,
            }),
        },
    )
    .await?;
    transaction.commit().await?;

    Ok(AdministratorGrant {
        role_id,
        role_created,
        added_permissions,
        newly_assigned,
    })
}
