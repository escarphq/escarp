// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use uuid::Uuid;

use crate::{articles::ArticleReference, moderation::ActorReference};

#[derive(Debug, Serialize, sqlx::FromRow)]
pub(super) struct PublicProtection {
    pub(super) id: Uuid,
    pub(super) reason: String,
    pub(super) created_at: String,
    pub(super) expires_at: Option<String>,
}

#[derive(Debug, Serialize)]
pub(super) struct ArticleProtectionStatus {
    pub(super) article: ArticleReference,
    pub(super) protection: Option<PublicProtection>,
    pub(super) can_edit: Option<bool>,
}

#[derive(Debug, Serialize)]
pub(super) struct Protection {
    pub(super) id: Uuid,
    pub(super) reason: String,
    pub(super) internal_note: Option<String>,
    pub(super) created_by: Option<ActorReference>,
    pub(super) created_at: String,
    pub(super) expires_at: Option<String>,
    pub(super) ended_at: Option<String>,
    pub(super) ended_by: Option<ActorReference>,
    pub(super) end_kind: Option<String>,
}

#[derive(Debug, Serialize)]
pub(super) struct ArticleProtection {
    pub(super) article: ArticleReference,
    pub(super) protection: Protection,
}

#[derive(Debug, Serialize)]
pub(super) struct ArticleProtectionHistory {
    pub(super) article: ArticleReference,
    pub(super) protections: Vec<Protection>,
    pub(super) next_cursor: Option<Uuid>,
}

#[derive(Debug, Serialize)]
pub(super) struct ListedProtection {
    pub(super) article: ArticleReference,
    #[serde(flatten)]
    pub(super) protection: Protection,
}

#[derive(Debug, Serialize)]
pub(super) struct ProtectionPage {
    pub(super) protections: Vec<ListedProtection>,
    pub(super) next_cursor: Option<Uuid>,
}
