// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::PgPool;

use super::repository;
use crate::{
    accounts::{
        IdentityId, IdentityKind,
        badges::{Badge, list_held_badges},
    },
    media::MediaId,
};

#[derive(Serialize)]
pub(crate) struct ExportedProfile {
    display_name: String,
    biography: String,
    avatar_media_id: Option<MediaId>,
    featured_badges: Vec<Badge>,
}

pub(crate) async fn find_exported_profile(
    pool: &PgPool,
    account: IdentityId,
) -> Result<Option<ExportedProfile>, sqlx::Error> {
    let mut connection = pool.acquire().await?;
    let Some(profile) = repository::find_own_profile(&mut connection, account).await? else {
        return Ok(None);
    };
    let badges = list_held_badges(&mut *connection, account, IdentityKind::User).await?;
    Ok(Some(ExportedProfile {
        display_name: profile.display_name,
        biography: profile.biography,
        avatar_media_id: profile.avatar_media_id.map(MediaId::from),
        featured_badges: badges
            .into_iter()
            .filter(|held| held.featured)
            .map(|held| held.badge)
            .collect(),
    }))
}
