// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use uuid::Uuid;

use crate::moderation::ActorReference;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum RestrictionState {
    Active,
    Expired,
    Lifted,
}

#[derive(Debug, Serialize)]
pub(super) struct Restriction {
    pub(super) id: Uuid,
    pub(super) identity: ActorReference,
    pub(super) reason: String,
    pub(super) internal_note: Option<String>,
    pub(super) created_by: Option<ActorReference>,
    pub(super) created_at: String,
    pub(super) expires_at: Option<String>,
    pub(super) ended_at: Option<String>,
    pub(super) ended_by: Option<ActorReference>,
    pub(super) end_note: Option<String>,
    pub(super) state: RestrictionState,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub(super) struct OwnRestriction {
    pub(super) id: Uuid,
    pub(super) reason: String,
    pub(super) created_at: String,
    pub(super) expires_at: Option<String>,
}

#[derive(Debug, Serialize)]
pub(super) struct RestrictionPage {
    pub(super) restrictions: Vec<Restriction>,
    pub(super) next_cursor: Option<Uuid>,
}
