// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use super::RoleId;
use crate::{
    accounts::IdentityId,
    moderation::utc_timestamp,
    pagination::{EXPORT_PAGE_SIZE, ExportPage},
};

#[derive(Serialize, sqlx::FromRow)]
pub(crate) struct ExportedRole {
    id: RoleId,
    name: String,
    assigned_at: String,
}

pub(crate) async fn list_exported_roles(
    pool: &PgPool,
    account: IdentityId,
    before: Option<RoleId>,
) -> Result<ExportPage<ExportedRole, RoleId>, sqlx::Error> {
    let roles = sqlx::query_as(concat!(
        "SELECT roles.id, roles.name, ",
        utc_timestamp!("role_assignments.created_at"),
        " AS assigned_at
         FROM role_assignments
         JOIN roles ON roles.id = role_assignments.role_id
         WHERE role_assignments.identity_id = $1
           AND role_assignments.role_id < COALESCE($2, $3)
         ORDER BY role_assignments.role_id DESC
         LIMIT $4"
    ))
    .bind(account)
    .bind(before)
    .bind(Uuid::max())
    .bind(EXPORT_PAGE_SIZE)
    .fetch_all(pool)
    .await?;
    Ok(ExportPage::from_rows(roles, |role: &ExportedRole| role.id))
}
