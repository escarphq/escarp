// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use uuid::Uuid;

use crate::accounts::{IdentityId, profiles::DefaultAvatarColor};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(transparent)]
pub(super) struct UserEmailId(Uuid);

impl UserEmailId {
    pub(super) fn generate() -> Self {
        Self(Uuid::now_v7())
    }
}

#[derive(Serialize, sqlx::FromRow)]
pub(crate) struct Account {
    pub(crate) id: IdentityId,
    pub(crate) username: String,
    pub(crate) display_name: String,
    #[sqlx(rename = "id", try_from = "IdentityId")]
    pub(crate) default_avatar_color: DefaultAvatarColor,
    pub(crate) email: Option<String>,
    pub(crate) email_verified: bool,
    pub(crate) registered_at: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_version_7_identifiers() {
        assert_eq!(UserEmailId::generate().0.get_version_num(), 7);
    }
}
