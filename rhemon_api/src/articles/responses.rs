// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::Document;
use serde::Serialize;

use std::collections::HashMap;

use super::{
    ArticleCursor, ArticleId, ArticlePage, ArticleRevision, ArticleSummary, RandomArticle,
    RedactionGeneration, RestoredFrom, RevisionId, RevisionMetadata, RevisionPage, TextKind,
    TranslationSource,
    previews::{ArticlePreview, PreviewCrop, PreviewImage},
};
use crate::{
    accounts::{IdentityId, IdentityKind},
    content_language::ContentLanguage,
    licences::LicenceReference,
    media::{Attribution, MediaId, VariantView, variant_views},
};

#[derive(Serialize)]
pub(super) struct AuthorResponse<'a> {
    pub(super) id: IdentityId,
    pub(super) username: &'a str,
    pub(super) kind: IdentityKind,
}

#[derive(Serialize)]
pub(super) struct RevisionAuthorResponse<'a> {
    id: IdentityId,
    username: &'a str,
    kind: IdentityKind,
}

#[derive(Serialize)]
pub(super) struct RevisionResponse<'a> {
    id: RevisionId,
    parent_id: Option<RevisionId>,
    author: RevisionAuthorResponse<'a>,
    summary: &'a str,
    created_at: &'a str,
    restored_from: Option<RestoredFromResponse<'a>>,
    reverted_revision_id: Option<RevisionId>,
    licence: Option<&'a LicenceReference>,
    redacted_at: Option<&'a str>,
    summary_redacted: bool,
}

#[derive(Serialize)]
struct RestoredFromResponse<'a> {
    revision_id: RevisionId,
    created_at: &'a str,
}

impl<'a> From<&'a RestoredFrom> for RestoredFromResponse<'a> {
    fn from(restored: &'a RestoredFrom) -> Self {
        Self {
            revision_id: restored.revision_id,
            created_at: &restored.created_at,
        }
    }
}

impl<'a> From<&'a RevisionMetadata> for RevisionResponse<'a> {
    fn from(revision: &'a RevisionMetadata) -> Self {
        Self {
            id: revision.id,
            parent_id: revision.parent_id,
            author: RevisionAuthorResponse {
                id: revision.author.id,
                username: &revision.author.username,
                kind: revision.author.kind,
            },
            summary: &revision.summary,
            created_at: &revision.created_at,
            restored_from: revision
                .restored_from
                .as_ref()
                .map(RestoredFromResponse::from),
            reverted_revision_id: revision.reverted_revision_id,
            licence: revision.licence.as_ref(),
            redacted_at: revision.redacted_at.as_deref(),
            summary_redacted: revision.summary_redacted,
        }
    }
}

#[derive(Serialize)]
struct TranslationSourceResponse<'a> {
    article_id: ArticleId,
    revision_id: RevisionId,
    language: ContentLanguage,
    slug: &'a str,
    title: &'a str,
    created_at: &'a str,
}

impl<'a> From<&'a TranslationSource> for TranslationSourceResponse<'a> {
    fn from(source: &'a TranslationSource) -> Self {
        Self {
            article_id: source.article_id,
            revision_id: source.revision_id,
            language: source.language,
            slug: &source.slug,
            title: &source.title,
            created_at: &source.created_at,
        }
    }
}

#[derive(Serialize)]
pub(super) struct ArticleResponse<'a> {
    id: ArticleId,
    slug: &'a str,
    language: ContentLanguage,
    text_kind: TextKind,
    title: &'a str,
    title_redacted: bool,
    translation_source: Option<TranslationSourceResponse<'a>>,
    revision: RevisionResponse<'a>,
    document: &'a Document,
    redaction_generation: RedactionGeneration,
}

impl<'a> From<&'a ArticleRevision> for ArticleResponse<'a> {
    fn from(article: &'a ArticleRevision) -> Self {
        Self {
            id: article.article_id,
            slug: &article.slug,
            language: article.language,
            text_kind: article.text_kind,
            title: &article.title,
            title_redacted: article.title_redacted,
            translation_source: article
                .translation_source
                .as_ref()
                .map(TranslationSourceResponse::from),
            revision: RevisionResponse::from(&article.revision),
            document: &article.document,
            redaction_generation: article.redaction_generation,
        }
    }
}

#[derive(Serialize)]
pub(super) struct RevisionListResponse<'a> {
    id: ArticleId,
    slug: &'a str,
    head_revision_id: RevisionId,
    language: ContentLanguage,
    text_kind: TextKind,
    title: &'a str,
    title_redacted: bool,
    revisions: Vec<RevisionResponse<'a>>,
    next_cursor: Option<RevisionId>,
}

impl<'a> From<&'a RevisionPage> for RevisionListResponse<'a> {
    fn from(page: &'a RevisionPage) -> Self {
        Self {
            id: page.article_id,
            slug: &page.slug,
            head_revision_id: page.head_revision_id,
            language: page.language,
            text_kind: page.text_kind,
            title: &page.title,
            title_redacted: page.title_redacted,
            revisions: page.revisions.iter().map(RevisionResponse::from).collect(),
            next_cursor: page.next_cursor,
        }
    }
}

#[derive(Serialize)]
struct ArticleSummaryResponse<'a> {
    id: ArticleId,
    slug: &'a str,
    language: ContentLanguage,
    text_kind: TextKind,
    title: &'a str,
    title_redacted: bool,
    created_at: &'a str,
    updated_at: &'a str,
    revision: RevisionResponse<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    preview: Option<Option<ArticlePreviewResponse<'a>>>,
}

#[derive(Serialize)]
struct ArticlePreviewResponse<'a> {
    excerpt: Option<&'a str>,
    excerpt_truncated: bool,
    image: Option<PreviewImageResponse<'a>>,
}

#[derive(Serialize)]
struct PreviewImageResponse<'a> {
    media_id: MediaId,
    alt: &'a str,
    crop: Option<PreviewCrop>,
    fit: Option<&'static str>,
    width: Option<u32>,
    height: Option<u32>,
    variants: Vec<VariantView>,
    attribution: &'a Attribution,
}

impl<'a> From<&'a ArticlePreview> for ArticlePreviewResponse<'a> {
    fn from(preview: &'a ArticlePreview) -> Self {
        Self {
            excerpt: preview.excerpt.as_deref(),
            excerpt_truncated: preview.excerpt_truncated,
            image: preview.image.as_ref().map(PreviewImageResponse::from),
        }
    }
}

impl<'a> From<&'a PreviewImage> for PreviewImageResponse<'a> {
    fn from(image: &'a PreviewImage) -> Self {
        Self {
            media_id: image.media.id,
            alt: &image.alt,
            crop: image.crop,
            fit: image.fit,
            width: image.media.width,
            height: image.media.height,
            variants: variant_views(image.media.id, image.media.variants.clone()),
            attribution: &image.media.attribution,
        }
    }
}

impl<'a> From<&'a ArticleSummary> for ArticleSummaryResponse<'a> {
    fn from(article: &'a ArticleSummary) -> Self {
        Self {
            id: article.article_id,
            slug: &article.slug,
            language: article.language,
            text_kind: article.text_kind,
            title: &article.title,
            title_redacted: article.title_redacted,
            created_at: &article.created_at,
            updated_at: &article.updated_at,
            revision: RevisionResponse::from(&article.revision),
            preview: None,
        }
    }
}

#[derive(Serialize)]
pub(super) struct ArticleListResponse<'a> {
    articles: Vec<ArticleSummaryResponse<'a>>,
    next_cursor: Option<ArticleCursor>,
}

impl<'a> From<&'a ArticlePage> for ArticleListResponse<'a> {
    fn from(page: &'a ArticlePage) -> Self {
        Self {
            articles: page
                .articles
                .iter()
                .map(ArticleSummaryResponse::from)
                .collect(),
            next_cursor: page.next_cursor,
        }
    }
}

impl<'a> ArticleListResponse<'a> {
    pub(super) fn with_previews(
        page: &'a ArticlePage,
        previews: &'a HashMap<ArticleId, ArticlePreview>,
    ) -> Self {
        let mut response = Self::from(page);
        for article in &mut response.articles {
            article.preview = Some(previews.get(&article.id).map(ArticlePreviewResponse::from));
        }
        response
    }
}

#[derive(Serialize)]
struct ArticleReferenceResponse<'a> {
    id: ArticleId,
    slug: &'a str,
    language: ContentLanguage,
}

#[derive(Serialize)]
pub(super) struct RandomArticleResponse<'a> {
    article: ArticleReferenceResponse<'a>,
}

impl<'a> From<&'a RandomArticle> for RandomArticleResponse<'a> {
    fn from(article: &'a RandomArticle) -> Self {
        Self {
            article: ArticleReferenceResponse {
                id: article.article_id,
                slug: &article.slug,
                language: article.language,
            },
        }
    }
}
