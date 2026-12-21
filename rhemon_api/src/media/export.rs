// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::PgPool;

use super::{
    Attribution, Media, MediaId, MediaStatus, MediaVisibility, VariantView,
    library::attach_variants, repository, variant_views,
};
use crate::{accounts::IdentityId, pagination::ExportPage};

#[derive(Serialize)]
pub(crate) struct ExportedMedia {
    id: MediaId,
    status: MediaStatus,
    visibility: MediaVisibility,
    content_type: Option<&'static str>,
    byte_size: u64,
    width: Option<u32>,
    height: Option<u32>,
    attribution: Option<Attribution>,
    failure: Option<String>,
    created_at: String,
    released_at: Option<String>,
    published_at: Option<String>,
    variants: Vec<VariantView>,
}

impl From<Media> for ExportedMedia {
    fn from(media: Media) -> Self {
        let is_removed = media.status == MediaStatus::Removed;
        Self {
            id: media.id,
            status: media.status,
            visibility: media.visibility,
            content_type: media.content_type,
            byte_size: media.byte_size,
            width: media.width,
            height: media.height,
            attribution: (!is_removed).then_some(media.attribution),
            failure: media.failure,
            created_at: media.created_at,
            released_at: media.released_at,
            published_at: media.published_at,
            variants: variant_views(media.id, media.variants),
        }
    }
}

pub(crate) async fn list_exported_media(
    pool: &PgPool,
    owner: IdentityId,
    before: Option<MediaId>,
) -> Result<ExportPage<ExportedMedia, MediaId>, sqlx::Error> {
    let mut page = repository::list_media_of_owner(pool, owner, before).await?;
    attach_variants(pool, &mut page.entries).await?;
    Ok(page.map(ExportedMedia::from))
}
