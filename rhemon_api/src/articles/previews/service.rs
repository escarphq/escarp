// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::HashMap;

use rhemon_core::document::Document;
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    extraction::PreviewContent,
    repository::{self, StoredPreview},
};
use crate::{
    articles::{ArticleId, ArticlePage},
    media::{Media, MediaId, MediaIdList, MediaResolution, MediaStatus, resolve_media},
};

const REBUILD_BATCH: i64 = 100;

#[derive(Debug, Clone)]
pub struct ArticlePreview {
    pub excerpt: Option<String>,
    pub excerpt_truncated: bool,
    pub image: Option<PreviewImage>,
}

#[derive(Debug, Clone)]
pub struct PreviewImage {
    pub alt: String,
    pub crop: Option<PreviewCrop>,
    pub fit: Option<&'static str>,
    pub media: Media,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreviewCrop {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PreviewRebuild {
    pub updated: u64,
    pub unreadable: u64,
}

pub(crate) fn derive_preview(document: &Document) -> PreviewContent {
    PreviewContent::from_document(document)
}

pub(crate) async fn record_article_preview(
    connection: &mut PgConnection,
    article: ArticleId,
    document: &Document,
) -> Result<(), sqlx::Error> {
    repository::store_head_preview(connection, article, None, &derive_preview(document)).await?;
    Ok(())
}

pub(crate) async fn advance_served_content(
    connection: &mut PgConnection,
    article: Uuid,
    rewritten_head: Option<&PreviewContent>,
) -> Result<(), sqlx::Error> {
    let article = ArticleId::from(article);
    let Some((previous, current)) = repository::advance_search_version(connection, article).await?
    else {
        return Ok(());
    };
    match rewritten_head {
        Some(content) => {
            repository::store_head_preview(connection, article, None, content).await?;
        }
        None => repository::carry_preview_forward(connection, article, previous, current).await?,
    }
    Ok(())
}

pub(crate) async fn load_previews(
    db: &PgPool,
    page: &ArticlePage,
) -> Result<HashMap<ArticleId, ArticlePreview>, sqlx::Error> {
    let served: Vec<_> = page
        .articles
        .iter()
        .map(|article| (article.article_id, article.revision.id))
        .collect();
    if served.is_empty() {
        return Ok(HashMap::new());
    }
    let stored = repository::find_served_previews(db, &served).await?;
    let mut media = resolve_preview_media(db, &stored).await?;
    Ok(stored
        .into_iter()
        .map(|preview| {
            let article = preview.article_id;
            (article, assemble_preview(preview, &mut media))
        })
        .collect())
}

async fn resolve_preview_media(
    db: &PgPool,
    stored: &[StoredPreview],
) -> Result<HashMap<MediaId, Media>, sqlx::Error> {
    let ids = stored
        .iter()
        .filter_map(|preview| preview.image_media_id)
        .map(MediaId::from);
    let Ok(list) = MediaIdList::from_ids(ids) else {
        tracing::warn!("too many preview images on one page");
        return Ok(HashMap::new());
    };
    if list.as_slice().is_empty() {
        return Ok(HashMap::new());
    }
    Ok(resolve_media(db, &list, None)
        .await?
        .into_iter()
        .filter_map(|resolved| match resolved.resolution {
            MediaResolution::Available(media) if is_presentable(&media) => {
                Some((resolved.id, *media))
            }
            _ => None,
        })
        .collect())
}

fn is_presentable(media: &Media) -> bool {
    media.status == MediaStatus::Ready && !media.variants.is_empty()
}

fn assemble_preview(preview: StoredPreview, media: &mut HashMap<MediaId, Media>) -> ArticlePreview {
    let image = preview.image_media_id.and_then(|id| {
        let crop = match preview.image_crop.map(serde_json::from_value::<PreviewCrop>) {
            Some(Ok(crop)) => Some(crop),
            Some(Err(_)) => {
                tracing::warn!(article_id = %preview.article_id.as_uuid(), "unreadable preview crop");
                return None;
            }
            None => None,
        };
        let media = media.get(&MediaId::from(id))?.clone();
        Some(PreviewImage {
            alt: preview.image_alt.clone().unwrap_or_default(),
            crop,
            fit: preview.image_fit.as_deref().map(|_| "contain"),
            media,
        })
    });
    ArticlePreview {
        excerpt: preview.excerpt,
        excerpt_truncated: preview.excerpt_truncated,
        image,
    }
}

pub async fn rebuild_article_previews(db: &PgPool) -> Result<PreviewRebuild, sqlx::Error> {
    let mut rebuild = PreviewRebuild::default();
    let mut after = None;
    loop {
        let stale = repository::find_stale_articles(db, after, REBUILD_BATCH).await?;
        let Some(&last) = stale.last() else {
            return Ok(rebuild);
        };
        for article in stale {
            match rebuild_one(db, article).await? {
                Rebuilt::Updated => rebuild.updated += 1,
                Rebuilt::Unreadable => rebuild.unreadable += 1,
                Rebuilt::Unchanged => {}
            }
        }
        after = Some(last);
    }
}

enum Rebuilt {
    Updated,
    Unreadable,
    Unchanged,
}

async fn rebuild_one(db: &PgPool, article: ArticleId) -> Result<Rebuilt, sqlx::Error> {
    let mut transaction = db.begin().await?;
    let Some((head, stored)) = repository::lock_served_head(&mut transaction, article).await?
    else {
        return Ok(Rebuilt::Unchanged);
    };
    let document = match Document::from_value(stored) {
        Ok(document) => document,
        Err(error) => {
            tracing::warn!(
                article_id = %article.as_uuid(),
                revision_id = %head.head_revision_id.as_uuid(),
                code = ?error.code(),
                "skipped an unreadable article preview"
            );
            return Ok(Rebuilt::Unreadable);
        }
    };
    let content = derive_preview(&document);
    drop(document);
    let stored =
        repository::store_head_preview(&mut transaction, article, Some(&head), &content).await?;
    transaction.commit().await?;
    Ok(if stored {
        Rebuilt::Updated
    } else {
        Rebuilt::Unchanged
    })
}
