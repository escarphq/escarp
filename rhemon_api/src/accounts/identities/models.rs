// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct IdentityId(Uuid);

impl IdentityId {
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }

    pub(crate) fn from_uuid(id: Uuid) -> Self {
        Self(id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityKind {
    User,
    Bot,
    Organization,
    System,
}

impl IdentityKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Bot => "bot",
            Self::Organization => "organization",
            Self::System => "system",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [Self::User, Self::Bot, Self::Organization, Self::System]
            .into_iter()
            .find(|kind| kind.as_str() == value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_version_7_identifiers() {
        let id = IdentityId::generate();

        assert_eq!(id.as_uuid().get_version_num(), 7);
    }

    #[test]
    fn generates_time_ordered_identifiers() {
        let first = IdentityId::generate();
        let second = IdentityId::generate();

        assert!(first.as_uuid() < second.as_uuid());
    }

    #[test]
    fn parses_stored_kinds() {
        for kind in [
            IdentityKind::User,
            IdentityKind::Bot,
            IdentityKind::Organization,
            IdentityKind::System,
        ] {
            assert_eq!(IdentityKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(IdentityKind::parse("User"), None);
    }
}
