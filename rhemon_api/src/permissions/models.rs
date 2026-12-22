// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use uuid::Uuid;

use super::catalog::PermissionSet;
use crate::{
    accounts::{DisplayName, DisplayNameError},
    pagination::TimestampCursor,
};

const ADMINISTRATOR_ROLE_NAME: &str = "Administrator";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct RoleId(Uuid);

impl RoleId {
    pub(crate) fn generate() -> Self {
        Self(Uuid::now_v7())
    }

    pub(crate) fn parse(input: &str) -> Option<Self> {
        Uuid::parse_str(input).ok().map(Self)
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleName(String);

impl RoleName {
    pub fn parse(input: &str) -> Result<Self, DisplayNameError> {
        DisplayName::parse(input).map(|name| Self(name.as_str().to_owned()))
    }

    pub(crate) fn administrator() -> Self {
        Self(ADMINISTRATOR_ROLE_NAME.to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct Role {
    pub(crate) id: RoleId,
    pub(crate) name: String,
    pub(crate) permissions: PermissionSet,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct RoleReference {
    pub(crate) id: RoleId,
    pub(crate) name: String,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub(crate) struct FoundIdentity {
    pub(crate) id: Uuid,
    pub(crate) username: String,
    pub(crate) display_name: String,
    pub(crate) kind: String,
    pub(crate) verified: bool,
    pub(crate) restricted: Option<bool>,
    pub(crate) created_at: String,
    #[serde(skip)]
    pub(crate) created_at_micros: i64,
}

impl FoundIdentity {
    pub(crate) fn cursor(&self) -> TimestampCursor {
        TimestampCursor {
            micros: self.created_at_micros,
            id: self.id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_names_follow_the_display_name_rules() {
        assert_eq!(
            RoleName::parse("  Moderator ").unwrap().as_str(),
            "Moderator"
        );
        assert!(RoleName::parse("   ").is_err());
        assert!(RoleName::parse("Admin\u{202E}").is_err());
        assert!(RoleName::parse("\u{200B}").is_err());
        assert!(RoleName::parse(&"a".repeat(65)).is_err());
    }

    #[test]
    fn administrator_role_name_is_valid() {
        assert_eq!(
            RoleName::parse(ADMINISTRATOR_ROLE_NAME),
            Ok(RoleName::administrator())
        );
    }
}
