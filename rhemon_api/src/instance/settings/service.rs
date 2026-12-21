// SPDX-License-Identifier: AGPL-3.0-only

use serde::Deserialize;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    InstanceAccess, InstanceSettings, RegistrationMode, SettingsRecord, find_settings_record,
    lock_settings, update_settings,
};
use crate::{
    accounts::IdentityId,
    instance::is_admitted,
    permissions::{AuthorityChange, Permission, RoleError, authorize},
};

const INSTANCE_TARGET: &str = "instance";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingsChange {
    pub access: Option<InstanceAccess>,
    pub registration: Option<RegistrationMode>,
}

impl SettingsChange {
    pub(super) fn is_empty(self) -> bool {
        self == Self::default()
    }

    fn apply_to(self, settings: InstanceSettings) -> InstanceSettings {
        InstanceSettings {
            access: self.access.unwrap_or(settings.access),
            registration: self.registration.unwrap_or(settings.registration),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("your account must be admitted before you make the instance private")]
    OwnAdmissionMissing,
    #[error(transparent)]
    Authority(#[from] RoleError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl SettingsError {
    pub fn leaves_no_administrator(&self) -> bool {
        matches!(self, Self::Authority(RoleError::LastAdministrator))
    }
}

pub async fn read_settings_record(
    pool: &PgPool,
    actor: Option<IdentityId>,
) -> Result<SettingsRecord, SettingsError> {
    if let Some(actor) = actor {
        authorize(pool, actor, &[Permission::InstanceConfigure]).await?;
    }
    Ok(find_settings_record(pool).await?)
}

pub async fn change_settings(
    pool: &PgPool,
    actor: Option<IdentityId>,
    requested: SettingsChange,
) -> Result<SettingsRecord, SettingsError> {
    let mut change = match actor {
        Some(actor) => AuthorityChange::begin(pool, actor, Permission::InstanceConfigure).await?,
        None => AuthorityChange::begin_from_command_line(pool).await?,
    };
    let previous = lock_settings(change.connection()).await?;
    let current = requested.apply_to(previous);
    if current != previous {
        update_settings(change.connection(), current, actor).await?;
    }
    if current.access != previous.access {
        if current.access == InstanceAccess::Private {
            require_access_after_closing(&mut change, actor).await?;
        }
        change
            .record(
                "instance.access_changed",
                INSTANCE_TARGET,
                Uuid::nil(),
                json!({ "previous": previous.access, "current": current.access }),
            )
            .await?;
    }
    if current.registration != previous.registration {
        change
            .record(
                "instance.registration_changed",
                INSTANCE_TARGET,
                Uuid::nil(),
                json!({ "previous": previous.registration, "current": current.registration }),
            )
            .await?;
    }
    let record = find_settings_record(change.connection()).await?;
    change.commit().await?;
    Ok(record)
}

async fn require_access_after_closing(
    change: &mut AuthorityChange,
    actor: Option<IdentityId>,
) -> Result<(), SettingsError> {
    if let Some(actor) = actor
        && !is_admitted(change.connection(), actor).await?
    {
        return Err(SettingsError::OwnAdmissionMissing);
    }
    if change.count_administrators().await? == 0 {
        return Err(RoleError::LastAdministrator.into());
    }
    Ok(())
}
