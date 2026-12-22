// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    models::{MediaStatus, MediaVisibility},
    repository::{self, ModeratedMediaRow},
};
use crate::{
    accounts::IdentityId,
    error::ApiError,
    moderation::{ActorReference, PageRequest},
    permissions::{Permission, RoleError, authorize},
};

#[derive(Debug, Default)]
pub(super) struct ModeratedMediaFilter {
    pub(super) owner: Option<IdentityId>,
    pub(super) status: Option<MediaStatus>,
    pub(super) visibility: Option<MediaVisibility>,
}

#[derive(Debug, Serialize)]
pub(super) struct MediaUsage {
    revisions: i64,
    articles: i64,
    profiles: i64,
}

#[derive(Debug, Serialize)]
pub(super) struct ModeratedMedia {
    id: Uuid,
    owner: ActorReference,
    status: String,
    visibility: String,
    released: bool,
    created_at: String,
    removed_at: Option<String>,
    removal_reason: Option<String>,
    byte_size: i64,
    content_type: Option<String>,
    width: Option<i32>,
    height: Option<i32>,
    used_by: MediaUsage,
}

#[derive(Debug, Serialize)]
pub(super) struct ModeratedMediaPage {
    media: Vec<ModeratedMedia>,
    next_cursor: Option<Uuid>,
}

impl From<ModeratedMediaRow> for ModeratedMedia {
    fn from(row: ModeratedMediaRow) -> Self {
        Self {
            id: row.id,
            owner: ActorReference {
                id: row.owner_id,
                username: row.owner_username,
            },
            status: row.status,
            visibility: row.visibility,
            released: row.released,
            created_at: row.created_at,
            removed_at: row.removed_at,
            removal_reason: row.removal_reason,
            byte_size: row.byte_size,
            content_type: row.content_type,
            width: row.width,
            height: row.height,
            used_by: MediaUsage {
                revisions: row.revisions,
                articles: row.articles,
                profiles: row.profiles,
            },
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub(super) enum ModeratedMediaError {
    #[error(transparent)]
    Role(#[from] RoleError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<ModeratedMediaError> for ApiError {
    fn from(error: ModeratedMediaError) -> Self {
        match error {
            ModeratedMediaError::Role(error) => error.into(),
            ModeratedMediaError::Database(error) => Self::internal(error),
        }
    }
}

pub(super) async fn list_media_for_moderation(
    db: &PgPool,
    actor: IdentityId,
    filter: &ModeratedMediaFilter,
    page: PageRequest,
) -> Result<ModeratedMediaPage, ModeratedMediaError> {
    authorize(db, actor, &[Permission::MediaRemove]).await?;
    let mut rows = repository::list_media_for_moderation(
        db,
        filter,
        page.before.unwrap_or(Uuid::max()),
        page.fetch_limit(),
    )
    .await?;
    let next_cursor = page.truncate(&mut rows, |row| row.id);
    Ok(ModeratedMediaPage {
        media: rows.into_iter().map(ModeratedMedia::from).collect(),
        next_cursor,
    })
}
