// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::json;
use sqlx::{PgConnection, PgExecutor, PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::{
    catalog::{Permission, PermissionSet},
    models::{Role, RoleId, RoleName, RoleReference},
    repository::{self, WriteRoleError},
};
use crate::{
    accounts::{IdentityId, find_active_identity, find_identity},
    audit::{AuditEvent, record_audit_event},
};

pub(super) const MAX_ROLES: i64 = 200;
const LISTED_ROLES_LIMIT: i64 = MAX_ROLES + 1;
const ROLE_TARGET: &str = "role";
const IDENTITY_TARGET: &str = "identity";

#[derive(Debug, thiserror::Error)]
pub enum RoleError {
    #[error("you do not have the permissions required for this action")]
    PermissionDenied,
    #[error("the role does not exist")]
    RoleNotFound,
    #[error("the account or bot does not exist")]
    IdentityNotFound,
    #[error("the role is not assigned to this account or bot")]
    AssignmentNotFound,
    #[error("only verified accounts and bots can hold roles")]
    IdentityNotEligible,
    #[error("a role with this name already exists")]
    NameTaken,
    #[error("no more roles can be created")]
    RoleLimitReached,
    #[error(
        "the change would leave no unrestricted account with access that holds every permission"
    )]
    LastAdministrator,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<WriteRoleError> for RoleError {
    fn from(error: WriteRoleError) -> Self {
        match error {
            WriteRoleError::NameTaken => Self::NameTaken,
            WriteRoleError::Database(error) => Self::Database(error),
        }
    }
}

pub(crate) struct AccountPermissions {
    pub(crate) roles: Vec<RoleReference>,
    pub(crate) permissions: PermissionSet,
}

pub(crate) async fn find_account_permissions(
    pool: &PgPool,
    identity_id: IdentityId,
) -> Result<AccountPermissions, sqlx::Error> {
    Ok(AccountPermissions {
        roles: repository::find_identity_roles(pool, identity_id).await?,
        permissions: repository::find_effective_permissions(pool, identity_id).await?,
    })
}

pub(crate) async fn authorize(
    pool: &PgPool,
    identity_id: IdentityId,
    accepted: &[Permission],
) -> Result<(), RoleError> {
    authorized_permissions(pool, identity_id, accepted)
        .await
        .map(drop)
}

pub(crate) async fn authorize_in_transaction(
    connection: &mut PgConnection,
    identity_id: IdentityId,
    accepted: &[Permission],
) -> Result<(), RoleError> {
    repository::share_role_changes_lock(connection).await?;
    let permissions = repository::find_effective_permissions(&mut *connection, identity_id).await?;
    require_any(&permissions, accepted)
}

pub(crate) async fn holds_permission(
    executor: impl PgExecutor<'_>,
    identity_id: IdentityId,
    permission: Permission,
) -> Result<bool, sqlx::Error> {
    let permissions = repository::find_effective_permissions(executor, identity_id).await?;
    Ok(permissions.contains(permission))
}

pub(super) async fn authorized_permissions(
    pool: &PgPool,
    identity_id: IdentityId,
    accepted: &[Permission],
) -> Result<PermissionSet, RoleError> {
    let permissions = repository::find_effective_permissions(pool, identity_id).await?;
    require_any(&permissions, accepted)?;
    Ok(permissions)
}

fn require_any(permissions: &PermissionSet, accepted: &[Permission]) -> Result<(), RoleError> {
    if accepted
        .iter()
        .any(|permission| permissions.contains(*permission))
    {
        Ok(())
    } else {
        Err(RoleError::PermissionDenied)
    }
}

pub(crate) async fn list_roles(pool: &PgPool, actor: IdentityId) -> Result<Vec<Role>, RoleError> {
    authorize(
        pool,
        actor,
        &[Permission::RolesManage, Permission::RolesAssign],
    )
    .await?;
    Ok(repository::list_roles(pool, LISTED_ROLES_LIMIT).await?)
}

pub(crate) async fn show_role(
    pool: &PgPool,
    actor: IdentityId,
    id: RoleId,
) -> Result<Role, RoleError> {
    authorize(
        pool,
        actor,
        &[Permission::RolesManage, Permission::RolesAssign],
    )
    .await?;
    repository::find_role(pool, id)
        .await?
        .ok_or(RoleError::RoleNotFound)
}

pub(crate) async fn list_identity_roles(
    pool: &PgPool,
    actor: IdentityId,
    identity: Uuid,
) -> Result<Vec<RoleReference>, RoleError> {
    authorize(pool, actor, &[Permission::RolesAssign]).await?;
    let identity_id = find_identity(pool, identity)
        .await?
        .ok_or(RoleError::IdentityNotFound)?;
    Ok(repository::find_identity_roles(pool, identity_id).await?)
}

pub(crate) struct AuthorityChange {
    transaction: Transaction<'static, Postgres>,
    actor: Option<IdentityId>,
    permissions: PermissionSet,
}

impl AuthorityChange {
    pub(crate) async fn begin(
        pool: &PgPool,
        actor: IdentityId,
        required: Permission,
    ) -> Result<Self, RoleError> {
        authorize(pool, actor, &[required]).await?;
        let mut transaction = pool.begin().await?;
        repository::lock_role_changes(&mut transaction).await?;
        let permissions = repository::find_effective_permissions(&mut *transaction, actor).await?;
        if !permissions.contains(required) {
            return Err(RoleError::PermissionDenied);
        }
        Ok(Self {
            transaction,
            actor: Some(actor),
            permissions,
        })
    }

    pub(crate) async fn begin_from_command_line(pool: &PgPool) -> Result<Self, RoleError> {
        let mut transaction = pool.begin().await?;
        repository::lock_role_changes(&mut transaction).await?;
        Ok(Self {
            transaction,
            actor: None,
            permissions: Permission::ALL.into_iter().collect(),
        })
    }

    pub(crate) fn connection(&mut self) -> &mut PgConnection {
        &mut self.transaction
    }

    fn require_all(&self, permissions: &PermissionSet) -> Result<(), RoleError> {
        if self.permissions.includes(permissions) {
            Ok(())
        } else {
            Err(RoleError::PermissionDenied)
        }
    }

    fn deny_if(exceeds: bool) -> Result<(), RoleError> {
        if exceeds {
            Err(RoleError::PermissionDenied)
        } else {
            Ok(())
        }
    }

    async fn find_manageable_role(&mut self, id: RoleId) -> Result<Role, RoleError> {
        let role = repository::find_role(self.connection(), id)
            .await?
            .ok_or(RoleError::RoleNotFound)?;
        let keys = self.permissions.keys();
        Self::deny_if(repository::role_exceeds(self.connection(), id, &keys).await?)?;
        Ok(role)
    }

    async fn require_manageable_holders(&mut self, role_id: RoleId) -> Result<(), RoleError> {
        let keys = self.permissions.keys();
        Self::deny_if(repository::role_holders_exceed(self.connection(), role_id, &keys).await?)
    }

    pub(crate) async fn require_manageable_identity(
        &mut self,
        identity_id: IdentityId,
    ) -> Result<(), RoleError> {
        if self.actor.is_none() {
            return Ok(());
        }
        let keys = self.permissions.keys();
        Self::deny_if(repository::identity_exceeds(self.connection(), identity_id, &keys).await?)
    }

    pub(crate) async fn count_administrators(&mut self) -> Result<i64, RoleError> {
        Ok(repository::count_effective_administrators(self.connection()).await?)
    }

    pub(crate) async fn ensure_administrator_remains(
        &mut self,
        before: i64,
    ) -> Result<(), RoleError> {
        if before > 0 && self.count_administrators().await? == 0 {
            return Err(RoleError::LastAdministrator);
        }
        Ok(())
    }

    pub(crate) async fn record(
        &mut self,
        action: &'static str,
        target_type: &'static str,
        target_id: Uuid,
        mut details: serde_json::Value,
    ) -> Result<(), RoleError> {
        if self.actor.is_none()
            && let Some(details) = details.as_object_mut()
        {
            details.insert("source".to_owned(), "command_line".into());
        }
        let event = AuditEvent {
            actor: self.actor,
            action,
            target_type,
            target_id,
            details,
        };
        record_audit_event(self.connection(), event).await?;
        Ok(())
    }

    pub(crate) async fn commit(self) -> Result<(), RoleError> {
        self.transaction.commit().await?;
        Ok(())
    }
}

pub(crate) async fn create_role(
    pool: &PgPool,
    actor: IdentityId,
    name: RoleName,
    permissions: PermissionSet,
) -> Result<Role, RoleError> {
    let mut change = AuthorityChange::begin(pool, actor, Permission::RolesManage).await?;
    change.require_all(&permissions)?;
    if repository::count_roles(change.connection()).await? >= MAX_ROLES {
        return Err(RoleError::RoleLimitReached);
    }

    let id = RoleId::generate();
    repository::insert_role(change.connection(), id, &name).await?;
    for permission in permissions.iter() {
        repository::insert_role_permission(change.connection(), id, permission).await?;
    }
    change
        .record(
            "role.created",
            ROLE_TARGET,
            id.as_uuid(),
            json!({ "name": name.as_str(), "permissions": permissions }),
        )
        .await?;
    let role = repository::find_role(change.connection(), id)
        .await?
        .ok_or(RoleError::RoleNotFound)?;
    change.commit().await?;
    Ok(role)
}

pub(crate) async fn rename_role(
    pool: &PgPool,
    actor: IdentityId,
    id: RoleId,
    name: RoleName,
) -> Result<Role, RoleError> {
    let mut change = AuthorityChange::begin(pool, actor, Permission::RolesManage).await?;
    let role = change.find_manageable_role(id).await?;
    if role.name == name.as_str() {
        return Ok(role);
    }

    repository::rename_role(change.connection(), id, &name).await?;
    change
        .record(
            "role.renamed",
            ROLE_TARGET,
            id.as_uuid(),
            json!({ "previous_name": role.name, "name": name.as_str() }),
        )
        .await?;
    let role = repository::find_role(change.connection(), id)
        .await?
        .ok_or(RoleError::RoleNotFound)?;
    change.commit().await?;
    Ok(role)
}

pub(crate) async fn delete_role(
    pool: &PgPool,
    actor: IdentityId,
    id: RoleId,
) -> Result<(), RoleError> {
    let mut change = AuthorityChange::begin(pool, actor, Permission::RolesManage).await?;
    let role = change.find_manageable_role(id).await?;
    change.require_manageable_holders(id).await?;
    let holders = repository::find_role_holders(change.connection(), id).await?;
    let administrators = change.count_administrators().await?;

    repository::delete_role(change.connection(), id).await?;
    change.ensure_administrator_remains(administrators).await?;
    change
        .record(
            "role.deleted",
            ROLE_TARGET,
            id.as_uuid(),
            json!({ "name": role.name, "permissions": role.permissions, "holders": holders }),
        )
        .await?;
    change.commit().await
}

pub(crate) async fn grant_role_permission(
    pool: &PgPool,
    actor: IdentityId,
    id: RoleId,
    permission: Permission,
) -> Result<(), RoleError> {
    let mut change = AuthorityChange::begin(pool, actor, Permission::RolesManage).await?;
    let role = change.find_manageable_role(id).await?;
    change.require_all(&[permission].into_iter().collect())?;
    change.require_manageable_holders(id).await?;

    if !repository::insert_role_permission(change.connection(), id, permission).await? {
        return Ok(());
    }
    change
        .record(
            "role.permission_granted",
            ROLE_TARGET,
            id.as_uuid(),
            json!({ "name": role.name, "permission": permission }),
        )
        .await?;
    change.commit().await
}

pub(crate) async fn revoke_role_permission(
    pool: &PgPool,
    actor: IdentityId,
    id: RoleId,
    permission: Permission,
) -> Result<(), RoleError> {
    let mut change = AuthorityChange::begin(pool, actor, Permission::RolesManage).await?;
    let role = change.find_manageable_role(id).await?;
    change.require_manageable_holders(id).await?;
    let administrators = change.count_administrators().await?;

    if !repository::delete_role_permission(change.connection(), id, permission).await? {
        return Ok(());
    }
    change.ensure_administrator_remains(administrators).await?;
    change
        .record(
            "role.permission_revoked",
            ROLE_TARGET,
            id.as_uuid(),
            json!({ "name": role.name, "permission": permission }),
        )
        .await?;
    change.commit().await
}

pub(crate) async fn assign_role(
    pool: &PgPool,
    actor: IdentityId,
    identity: Uuid,
    role_id: RoleId,
) -> Result<(), RoleError> {
    let mut change = AuthorityChange::begin(pool, actor, Permission::RolesAssign).await?;
    let role = change.find_manageable_role(role_id).await?;
    let identity_id = match find_active_identity(change.connection(), identity).await? {
        Some(identity_id) => identity_id,
        None if find_identity(change.connection(), identity)
            .await?
            .is_some() =>
        {
            return Err(RoleError::IdentityNotEligible);
        }
        None => return Err(RoleError::IdentityNotFound),
    };
    change.require_manageable_identity(identity_id).await?;

    if !repository::insert_role_assignment(change.connection(), identity_id, role_id, Some(actor))
        .await?
    {
        return Ok(());
    }
    change
        .record(
            "role.assigned",
            IDENTITY_TARGET,
            identity_id.as_uuid(),
            json!({ "role_id": role_id, "role_name": role.name }),
        )
        .await?;
    change.commit().await
}

pub(crate) async fn unassign_role(
    pool: &PgPool,
    actor: IdentityId,
    identity: Uuid,
    role_id: RoleId,
) -> Result<(), RoleError> {
    let mut change = AuthorityChange::begin(pool, actor, Permission::RolesAssign).await?;
    let role = change.find_manageable_role(role_id).await?;
    let identity_id = find_identity(change.connection(), identity)
        .await?
        .ok_or(RoleError::IdentityNotFound)?;
    change.require_manageable_identity(identity_id).await?;
    let administrators = change.count_administrators().await?;

    if !repository::delete_role_assignment(change.connection(), identity_id, role_id).await? {
        return Err(RoleError::AssignmentNotFound);
    }
    change.ensure_administrator_remains(administrators).await?;
    change
        .record(
            "role.unassigned",
            IDENTITY_TARGET,
            identity_id.as_uuid(),
            json!({ "role_id": role_id, "role_name": role.name }),
        )
        .await?;
    change.commit().await
}
