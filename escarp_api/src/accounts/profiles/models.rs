// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;

use crate::accounts::{IdentityId, badges::PublicBadge};

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct PublicProfile {
    pub id: IdentityId,
    pub username: String,
    pub display_name: String,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub(crate) struct OwnProfile {
    pub(crate) display_name: String,
    pub(crate) biography: String,
}

#[derive(sqlx::FromRow)]
pub(super) struct PublicUserRow {
    pub(super) id: IdentityId,
    pub(super) username: String,
    pub(super) kind: String,
    pub(super) display_name: String,
    pub(super) biography: String,
    pub(super) registered_at: String,
}

#[derive(Serialize)]
pub(super) struct PublicUser {
    pub(super) id: IdentityId,
    pub(super) username: String,
    pub(super) display_name: String,
    pub(super) biography: String,
    pub(super) registered_at: String,
    pub(super) badges: Vec<PublicBadge>,
}
