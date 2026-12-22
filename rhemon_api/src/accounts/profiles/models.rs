// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use uuid::Uuid;

use super::DefaultAvatarColor;
use crate::{
    accounts::{IdentityId, PublicBot, badges::PublicBadge},
    media::{Attribution, MediaId, VariantView},
};

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct PublicProfile {
    pub id: IdentityId,
    pub username: String,
    pub display_name: String,
}

#[derive(Serialize)]
pub(super) struct Avatar {
    pub(super) media_id: MediaId,
    pub(super) attribution: Attribution,
    pub(super) variants: Vec<VariantView>,
}

#[derive(sqlx::FromRow)]
pub(super) struct LockedProfile {
    pub(super) version: i64,
    pub(super) avatar: Option<MediaId>,
}

#[derive(sqlx::FromRow)]
pub(super) struct OwnProfileRow {
    pub(super) id: IdentityId,
    pub(super) username: String,
    pub(super) display_name: String,
    pub(super) biography: String,
    pub(super) avatar_media_id: Option<Uuid>,
    pub(super) version: i64,
}

#[derive(Serialize)]
pub(super) struct OwnProfile {
    pub(super) username: String,
    pub(super) display_name: String,
    pub(super) biography: String,
    pub(super) default_avatar_color: DefaultAvatarColor,
    pub(super) avatar: Option<Avatar>,
    pub(super) version: i64,
}

#[derive(sqlx::FromRow)]
pub(super) struct PublicUserRow {
    pub(super) id: IdentityId,
    pub(super) username: String,
    pub(super) kind: String,
    pub(super) display_name: String,
    pub(super) biography: String,
    pub(super) avatar_media_id: Option<Uuid>,
    pub(super) registered_at: String,
}

#[derive(Serialize)]
pub(super) struct PublicUser {
    pub(super) username: String,
    pub(super) display_name: String,
    pub(super) biography: String,
    pub(super) default_avatar_color: DefaultAvatarColor,
    pub(super) avatar: Option<Avatar>,
    pub(super) registered_at: String,
    pub(super) badges: Vec<PublicBadge>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) bot: Option<PublicBot>,
}
