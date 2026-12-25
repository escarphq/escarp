// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{Diagnostic, Document};
use serde::Serialize;
use uuid::Uuid;

use super::{
    Draft, DraftId, DraftKind, DraftMetadata, DraftTranslationSource, DraftVersion, SavedDraft,
};
use crate::{
    articles::{ArticleId, RedactionGeneration, RevisionId, TextKind},
    content_language::ContentLanguage,
    licences::ConsentStatus,
};

#[derive(Serialize)]
struct DraftTranslationSourceResponse {
    article_id: ArticleId,
    revision_id: RevisionId,
}

impl From<DraftTranslationSource> for DraftTranslationSourceResponse {
    fn from(source: DraftTranslationSource) -> Self {
        Self {
            article_id: source.article_id,
            revision_id: source.revision_id,
        }
    }
}

#[derive(Serialize)]
struct DraftMetadataResponse<'a> {
    id: DraftId,
    kind: DraftKind,
    version: DraftVersion,
    article_id: Option<ArticleId>,
    base_revision_id: Option<Uuid>,
    slug: Option<&'a str>,
    language: ContentLanguage,
    text_kind: Option<TextKind>,
    translation_source: Option<DraftTranslationSourceResponse>,
    title: &'a str,
    created_at: &'a str,
    updated_at: &'a str,
    redacted_at: Option<&'a str>,
}

impl<'a> From<&'a DraftMetadata> for DraftMetadataResponse<'a> {
    fn from(metadata: &'a DraftMetadata) -> Self {
        Self {
            id: metadata.id,
            kind: metadata.kind,
            version: metadata.version,
            article_id: metadata.article_id,
            base_revision_id: metadata.base_revision_id,
            slug: metadata.slug.as_deref(),
            language: metadata.language,
            text_kind: metadata.text_kind,
            translation_source: metadata
                .translation_source
                .map(DraftTranslationSourceResponse::from),
            title: &metadata.title,
            created_at: &metadata.created_at,
            updated_at: &metadata.updated_at,
            redacted_at: metadata.redacted_at.as_deref(),
        }
    }
}

#[derive(Serialize)]
struct DiagnosticResponse {
    code: &'static str,
    location: Option<String>,
}

impl From<&Diagnostic> for DiagnosticResponse {
    fn from(diagnostic: &Diagnostic) -> Self {
        Self {
            code: diagnostic.code.as_str(),
            location: diagnostic.location.map(|location| location.to_string()),
        }
    }
}

#[derive(Serialize)]
pub(super) struct DraftListResponse<'a> {
    drafts: Vec<DraftMetadataResponse<'a>>,
}

impl<'a> From<&'a [DraftMetadata]> for DraftListResponse<'a> {
    fn from(drafts: &'a [DraftMetadata]) -> Self {
        Self {
            drafts: drafts.iter().map(DraftMetadataResponse::from).collect(),
        }
    }
}

#[derive(Serialize)]
pub(super) struct DraftResponse<'a> {
    draft: DraftMetadataResponse<'a>,
    licence_consent: &'a ConsentStatus,
    redaction_generation: RedactionGeneration,
    document: &'a Document,
    diagnostics: Vec<DiagnosticResponse>,
    diagnostics_truncated: bool,
}

impl<'a> From<&'a Draft> for DraftResponse<'a> {
    fn from(draft: &'a Draft) -> Self {
        Self {
            draft: DraftMetadataResponse::from(&draft.metadata),
            licence_consent: &draft.licence_consent,
            redaction_generation: draft.redaction_generation,
            document: &draft.document,
            diagnostics: draft
                .diagnostics
                .iter()
                .map(DiagnosticResponse::from)
                .collect(),
            diagnostics_truncated: draft.diagnostics_truncated,
        }
    }
}

#[derive(Serialize)]
pub(super) struct SavedDraftResponse<'a> {
    draft: DraftMetadataResponse<'a>,
    licence_consent: &'a ConsentStatus,
    diagnostics: Vec<DiagnosticResponse>,
    diagnostics_truncated: bool,
}

impl<'a> From<&'a SavedDraft> for SavedDraftResponse<'a> {
    fn from(saved: &'a SavedDraft) -> Self {
        Self {
            draft: DraftMetadataResponse::from(&saved.metadata),
            licence_consent: &saved.licence_consent,
            diagnostics: saved
                .diagnostics
                .iter()
                .map(DiagnosticResponse::from)
                .collect(),
            diagnostics_truncated: saved.diagnostics_truncated,
        }
    }
}
