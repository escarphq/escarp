// SPDX-License-Identifier: AGPL-3.0-only

mod handlers;
mod service;

use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use crate::{
    accounts::IdentityId,
    moderation::{ActorReference, utc_timestamp},
};

pub(super) use handlers::routes;
pub use service::{SettingsChange, SettingsError, change_settings, read_settings_record};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum InstanceAccess {
    Private,
    Public,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum RegistrationMode {
    Closed,
    InvitationOnly,
    Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::FromRow)]
pub(crate) struct InstanceSettings {
    pub(crate) access: InstanceAccess,
    pub(crate) registration: RegistrationMode,
}

#[derive(Debug, Serialize)]
pub struct SettingsRecord {
    pub access: InstanceAccess,
    pub registration: RegistrationMode,
    pub updated_at: String,
    pub updated_by: Option<ActorReference>,
}

pub(crate) async fn read_settings(
    executor: impl PgExecutor<'_>,
) -> Result<InstanceSettings, sqlx::Error> {
    sqlx::query_as("SELECT access, registration FROM instance_settings")
        .fetch_one(executor)
        .await
}

pub(crate) async fn share_settings(
    transaction: &mut PgConnection,
) -> Result<InstanceSettings, sqlx::Error> {
    sqlx::query_as("SELECT access, registration FROM instance_settings FOR SHARE")
        .fetch_one(transaction)
        .await
}

async fn lock_settings(connection: &mut PgConnection) -> Result<InstanceSettings, sqlx::Error> {
    sqlx::query_as("SELECT access, registration FROM instance_settings FOR UPDATE")
        .fetch_one(connection)
        .await
}

async fn update_settings(
    connection: &mut PgConnection,
    settings: InstanceSettings,
    actor: Option<IdentityId>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE instance_settings
         SET access = $1, registration = $2, updated_at = now(), updated_by = $3",
    )
    .bind(settings.access)
    .bind(settings.registration)
    .bind(actor)
    .execute(connection)
    .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct SettingsRow {
    access: InstanceAccess,
    registration: RegistrationMode,
    updated_at: String,
    updated_by: Option<Uuid>,
    updated_by_username: Option<String>,
}

async fn find_settings_record(
    executor: impl PgExecutor<'_>,
) -> Result<SettingsRecord, sqlx::Error> {
    let row: SettingsRow = sqlx::query_as(concat!(
        "SELECT instance_settings.access,
                instance_settings.registration,
                ",
        utc_timestamp!("instance_settings.updated_at"),
        " AS updated_at,
                instance_settings.updated_by,
                identities.username AS updated_by_username
         FROM instance_settings
         LEFT JOIN identities ON identities.id = instance_settings.updated_by"
    ))
    .fetch_one(executor)
    .await?;
    Ok(SettingsRecord {
        access: row.access,
        registration: row.registration,
        updated_at: row.updated_at,
        updated_by: ActorReference::from_columns(row.updated_by, row.updated_by_username),
    })
}
