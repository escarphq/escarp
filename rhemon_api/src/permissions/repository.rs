// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use super::{
    catalog::{Permission, PermissionSet},
    models::{FoundIdentity, Role, RoleId, RoleName, RoleReference},
};
use crate::{
    accounts::{IdentityId, restriction_is_active},
    database::violated_unique_constraint,
    pagination::TimestampCursor,
};

const ROLE_NAME_UNIQUE_CONSTRAINT: &str = "roles_name_key";
const ROLE_CHANGES_LOCK_KEY: i64 = 0x6573_6361_7270_726f;

macro_rules! role_columns {
    () => {
        "roles.id, roles.name,
         COALESCE(
             (SELECT array_agg(role_permissions.permission ORDER BY role_permissions.permission)
              FROM role_permissions WHERE role_permissions.role_id = roles.id),
             '{}'
         ) AS permissions,
         to_char(roles.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
             AS created_at,
         to_char(roles.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
             AS updated_at"
    };
}

#[derive(sqlx::FromRow)]
struct RoleRow {
    id: RoleId,
    name: String,
    permissions: Vec<String>,
    created_at: String,
    updated_at: String,
}

impl From<RoleRow> for Role {
    fn from(row: RoleRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            permissions: PermissionSet::from_keys(row.permissions.iter().map(String::as_str)),
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub(super) enum WriteRoleError {
    #[error("the role name is already taken")]
    NameTaken,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub(super) async fn lock_role_changes(connection: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(ROLE_CHANGES_LOCK_KEY)
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn share_role_changes_lock(
    connection: &mut PgConnection,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock_shared($1)")
        .bind(ROLE_CHANGES_LOCK_KEY)
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn find_effective_permissions(
    executor: impl PgExecutor<'_>,
    identity_id: IdentityId,
) -> Result<PermissionSet, sqlx::Error> {
    let keys: Vec<String> = sqlx::query_scalar(concat!(
        "SELECT DISTINCT role_permissions.permission
         FROM role_assignments
         JOIN role_permissions ON role_permissions.role_id = role_assignments.role_id
         JOIN identities ON identities.id = role_assignments.identity_id
         WHERE role_assignments.identity_id = $1
           AND identities.kind = 'user'
           AND NOT EXISTS (
               SELECT 1 FROM account_restrictions
               WHERE account_restrictions.identity_id = $1 AND ",
        restriction_is_active!(),
        ")"
    ))
    .bind(identity_id)
    .fetch_all(executor)
    .await?;
    Ok(PermissionSet::from_keys(keys.iter().map(String::as_str)))
}

pub(super) async fn find_identity_roles(
    executor: impl PgExecutor<'_>,
    identity_id: IdentityId,
) -> Result<Vec<RoleReference>, sqlx::Error> {
    sqlx::query_as::<_, (RoleId, String)>(
        "SELECT roles.id, roles.name
         FROM role_assignments
         JOIN roles ON roles.id = role_assignments.role_id
         WHERE role_assignments.identity_id = $1
         ORDER BY lower(roles.name), roles.id",
    )
    .bind(identity_id)
    .fetch_all(executor)
    .await
    .map(|rows| {
        rows.into_iter()
            .map(|(id, name)| RoleReference { id, name })
            .collect()
    })
}

macro_rules! found_identity_columns {
    () => {
        concat!(
            "identities.id,
             identities.username,
             COALESCE(profiles.display_name, identities.username) AS display_name,
             identities.kind,
             (identities.kind = 'bot'
                 OR (identities.kind = 'user'
                     AND users.id IS NOT NULL
                     AND users.verification_deadline IS NULL)) AS verified,
             EXISTS (
                 SELECT 1 FROM account_restrictions
                 WHERE account_restrictions.identity_id = identities.id AND ",
            restriction_is_active!(),
            "    ) AS restricted,
             to_char(identities.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                 AS created_at,
             (extract(epoch FROM identities.created_at) * 1000000)::int8 AS created_at_micros
             FROM identities
             LEFT JOIN profiles ON profiles.identity_id = identities.id
             LEFT JOIN users ON users.id = identities.id"
        )
    };
}

pub(super) async fn find_identities_by_prefix(
    executor: impl PgExecutor<'_>,
    username_prefix: &str,
    holder_of: Option<Permission>,
    limit: i64,
) -> Result<Vec<FoundIdentity>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT * FROM (
             SELECT ",
        found_identity_columns!(),
        "    WHERE identities.username LIKE $1
         ) AS found
         WHERE $2::text IS NULL
             OR (found.kind = 'user'
                 AND found.verified
                 AND NOT found.restricted
                 AND EXISTS (
                     SELECT 1 FROM role_assignments
                     JOIN role_permissions
                         ON role_permissions.role_id = role_assignments.role_id
                     WHERE role_assignments.identity_id = found.id
                       AND role_permissions.permission = $2))
         ORDER BY found.username
         LIMIT $3"
    ))
    .bind(format!("{}%", escape_like_wildcards(username_prefix)))
    .bind(holder_of.map(Permission::key))
    .bind(limit)
    .fetch_all(executor)
    .await
}

pub(super) async fn list_identities(
    executor: impl PgExecutor<'_>,
    before: Option<TimestampCursor>,
    limit: i64,
) -> Result<Vec<FoundIdentity>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        found_identity_columns!(),
        " WHERE (identities.created_at, identities.id) < (
               COALESCE('epoch'::timestamptz + $1 * interval '1 microsecond', 'infinity'),
               $2
           )
         ORDER BY identities.created_at DESC, identities.id DESC
         LIMIT $3"
    ))
    .bind(before.map(|cursor| cursor.micros))
    .bind(before.map_or(Uuid::max(), |cursor| cursor.id))
    .bind(limit)
    .fetch_all(executor)
    .await
}

pub(super) async fn find_identity_overview(
    executor: impl PgExecutor<'_>,
    identity: Uuid,
) -> Result<Option<FoundIdentity>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        found_identity_columns!(),
        " WHERE identities.id = $1"
    ))
    .bind(identity)
    .fetch_optional(executor)
    .await
}

fn escape_like_wildcards(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if matches!(character, '\\' | '%' | '_') {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

pub(super) async fn count_effective_administrators(
    connection: &mut PgConnection,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "SELECT count(*) FROM (
             SELECT role_assignments.identity_id
             FROM role_assignments
             JOIN identities ON identities.id = role_assignments.identity_id
             JOIN users ON users.id = identities.id
             JOIN role_permissions ON role_permissions.role_id = role_assignments.role_id
             WHERE identities.kind = 'user'
               AND users.verification_deadline IS NULL
               AND role_permissions.permission = ANY($1)
               AND NOT EXISTS (
                   SELECT 1 FROM account_restrictions
                   WHERE account_restrictions.identity_id = role_assignments.identity_id AND ",
        restriction_is_active!(),
        ")
               AND (
                   EXISTS (SELECT 1 FROM instance_settings WHERE access = 'public')
                   OR EXISTS (
                       SELECT 1 FROM instance_admissions
                       WHERE instance_admissions.identity_id = role_assignments.identity_id))
             GROUP BY role_assignments.identity_id
             HAVING count(DISTINCT role_permissions.permission) = cardinality($1)
         ) AS administrators"
    ))
    .bind(Permission::all_keys())
    .fetch_one(connection)
    .await
}

pub(super) async fn role_exceeds(
    connection: &mut PgConnection,
    role_id: RoleId,
    permissions: &[&str],
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM role_permissions
             WHERE role_id = $1 AND NOT (permission = ANY($2))
         )",
    )
    .bind(role_id)
    .bind(permissions)
    .fetch_one(connection)
    .await
}

pub(super) async fn identity_exceeds(
    connection: &mut PgConnection,
    identity_id: IdentityId,
    permissions: &[&str],
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM role_assignments
             JOIN role_permissions ON role_permissions.role_id = role_assignments.role_id
             WHERE role_assignments.identity_id = $1
               AND NOT (role_permissions.permission = ANY($2))
         )",
    )
    .bind(identity_id)
    .bind(permissions)
    .fetch_one(connection)
    .await
}

pub(super) async fn role_holders_exceed(
    connection: &mut PgConnection,
    role_id: RoleId,
    permissions: &[&str],
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM role_assignments AS holders
             JOIN role_assignments AS held ON held.identity_id = holders.identity_id
             JOIN role_permissions ON role_permissions.role_id = held.role_id
             WHERE holders.role_id = $1 AND NOT (role_permissions.permission = ANY($2))
         )",
    )
    .bind(role_id)
    .bind(permissions)
    .fetch_one(connection)
    .await
}

pub(super) async fn find_role_holders(
    connection: &mut PgConnection,
    role_id: RoleId,
) -> Result<Vec<IdentityId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT identity_id FROM role_assignments WHERE role_id = $1 ORDER BY identity_id",
    )
    .bind(role_id)
    .fetch_all(connection)
    .await
}

pub(super) async fn role_has_other_holders(
    connection: &mut PgConnection,
    role_id: RoleId,
    identity_id: IdentityId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM role_assignments WHERE role_id = $1 AND identity_id <> $2
         )",
    )
    .bind(role_id)
    .bind(identity_id)
    .fetch_one(connection)
    .await
}

pub(super) async fn list_roles(
    executor: impl PgExecutor<'_>,
    limit: i64,
) -> Result<Vec<Role>, sqlx::Error> {
    let rows: Vec<RoleRow> = sqlx::query_as(concat!(
        "SELECT ",
        role_columns!(),
        " FROM roles ORDER BY lower(roles.name), roles.id LIMIT $1"
    ))
    .bind(limit)
    .fetch_all(executor)
    .await?;
    Ok(rows.into_iter().map(Role::from).collect())
}

pub(super) async fn find_role(
    executor: impl PgExecutor<'_>,
    id: RoleId,
) -> Result<Option<Role>, sqlx::Error> {
    let row: Option<RoleRow> = sqlx::query_as(concat!(
        "SELECT ",
        role_columns!(),
        " FROM roles WHERE roles.id = $1"
    ))
    .bind(id)
    .fetch_optional(executor)
    .await?;
    Ok(row.map(Role::from))
}

pub(super) async fn find_role_by_name(
    connection: &mut PgConnection,
    name: &RoleName,
) -> Result<Option<Role>, sqlx::Error> {
    let row: Option<RoleRow> = sqlx::query_as(concat!(
        "SELECT ",
        role_columns!(),
        " FROM roles WHERE lower(roles.name) = lower($1)"
    ))
    .bind(name.as_str())
    .fetch_optional(connection)
    .await?;
    Ok(row.map(Role::from))
}

pub(super) async fn count_roles(connection: &mut PgConnection) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT count(*) FROM roles")
        .fetch_one(connection)
        .await
}

pub(super) async fn insert_role(
    connection: &mut PgConnection,
    id: RoleId,
    name: &RoleName,
) -> Result<(), WriteRoleError> {
    sqlx::query("INSERT INTO roles (id, name) VALUES ($1, $2)")
        .bind(id)
        .bind(name.as_str())
        .execute(connection)
        .await
        .map_err(write_role_error)?;
    Ok(())
}

pub(super) async fn rename_role(
    connection: &mut PgConnection,
    id: RoleId,
    name: &RoleName,
) -> Result<(), WriteRoleError> {
    sqlx::query("UPDATE roles SET name = $2, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(name.as_str())
        .execute(connection)
        .await
        .map_err(write_role_error)?;
    Ok(())
}

fn write_role_error(error: sqlx::Error) -> WriteRoleError {
    match violated_unique_constraint(&error) {
        Some(ROLE_NAME_UNIQUE_CONSTRAINT) => WriteRoleError::NameTaken,
        _ => WriteRoleError::Database(error),
    }
}

pub(super) async fn delete_role(
    connection: &mut PgConnection,
    id: RoleId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM roles WHERE id = $1")
        .bind(id)
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn insert_role_permission(
    connection: &mut PgConnection,
    role_id: RoleId,
    permission: Permission,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "INSERT INTO role_permissions (role_id, permission) VALUES ($1, $2)
         ON CONFLICT DO NOTHING",
    )
    .bind(role_id)
    .bind(permission.key())
    .execute(&mut *connection)
    .await?;
    touch_role(connection, role_id, result.rows_affected()).await
}

pub(super) async fn delete_role_permission(
    connection: &mut PgConnection,
    role_id: RoleId,
    permission: Permission,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM role_permissions WHERE role_id = $1 AND permission = $2")
        .bind(role_id)
        .bind(permission.key())
        .execute(&mut *connection)
        .await?;
    touch_role(connection, role_id, result.rows_affected()).await
}

async fn touch_role(
    connection: &mut PgConnection,
    role_id: RoleId,
    changed_rows: u64,
) -> Result<bool, sqlx::Error> {
    if changed_rows == 0 {
        return Ok(false);
    }
    sqlx::query("UPDATE roles SET updated_at = now() WHERE id = $1")
        .bind(role_id)
        .execute(connection)
        .await?;
    Ok(true)
}

pub(super) async fn insert_role_assignment(
    connection: &mut PgConnection,
    identity_id: IdentityId,
    role_id: RoleId,
    assigned_by: Option<IdentityId>,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "INSERT INTO role_assignments (identity_id, role_id, assigned_by) VALUES ($1, $2, $3)
         ON CONFLICT DO NOTHING",
    )
    .bind(identity_id)
    .bind(role_id)
    .bind(assigned_by)
    .execute(connection)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub(super) async fn delete_role_assignment(
    connection: &mut PgConnection,
    identity_id: IdentityId,
    role_id: RoleId,
) -> Result<bool, sqlx::Error> {
    let result =
        sqlx::query("DELETE FROM role_assignments WHERE identity_id = $1 AND role_id = $2")
            .bind(identity_id)
            .bind(role_id)
            .execute(connection)
            .await?;
    Ok(result.rows_affected() == 1)
}
