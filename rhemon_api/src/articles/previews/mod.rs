// SPDX-License-Identifier: AGPL-3.0-only

mod extraction;
mod repository;
mod service;

pub(in crate::articles) use extraction::shorten as shorten_excerpt;
pub use service::{
    ArticlePreview, PreviewCrop, PreviewImage, PreviewRebuild, rebuild_article_previews,
};
pub(crate) use service::{
    advance_served_content, derive_preview, load_previews, record_article_preview,
};
