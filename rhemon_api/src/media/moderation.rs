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

const COUNTED_REVISIONS: i64 = 1000;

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
    capped: bool,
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
                revisions: row.revisions.min(COUNTED_REVISIONS),
                articles: row.articles,
                profiles: row.profiles,
                capped: row.revisions > COUNTED_REVISIONS,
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
        COUNTED_REVISIONS,
    )
    .await?;
    let next_cursor = page.truncate(&mut rows, |row| row.id);
    Ok(ModeratedMediaPage {
        media: rows.into_iter().map(ModeratedMedia::from).collect(),
        next_cursor,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(revisions: i64) -> ModeratedMediaRow {
        ModeratedMediaRow {
            id: Uuid::now_v7(),
            owner_id: Uuid::now_v7(),
            owner_username: "jane".to_owned(),
            status: "ready".to_owned(),
            visibility: "public".to_owned(),
            released: true,
            created_at: "2026-12-22T00:00:00Z".to_owned(),
            removed_at: None,
            removal_reason: None,
            byte_size: 1,
            content_type: None,
            width: None,
            height: None,
            revisions,
            articles: 1,
            profiles: 0,
        }
    }

    #[test]
    fn caps_the_counted_revisions() {
        let exact = ModeratedMedia::from(row(COUNTED_REVISIONS)).used_by;
        assert_eq!(exact.revisions, COUNTED_REVISIONS);
        assert!(!exact.capped);

        let capped = ModeratedMedia::from(row(COUNTED_REVISIONS + 1)).used_by;
        assert_eq!(capped.revisions, COUNTED_REVISIONS);
        assert!(capped.capped);
    }
}
