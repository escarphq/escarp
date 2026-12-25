// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{Diagnostic, Document, DocumentKind};
use serde::Serialize;
use uuid::Uuid;

use crate::{
    accounts::ProfileRevisionId,
    articles::{ArticleId, ArticleSlug, RedactionGeneration, RevisionId, TextKind},
    content_language::ContentLanguage,
    licences::ConsentStatus,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct DraftId(Uuid);

impl DraftId {
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl From<Uuid> for DraftId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct DraftVersion(i64);

impl DraftVersion {
    pub const FIRST: Self = Self(1);

    pub fn new(version: i64) -> Option<Self> {
        (version > 0).then_some(Self(version))
    }

    pub fn get(self) -> i64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DraftKind {
    Article,
    Profile,
}

impl DraftKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Article => "article",
            Self::Profile => "profile",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "article" => Some(Self::Article),
            "profile" => Some(Self::Profile),
            _ => None,
        }
    }

    pub(super) fn document_kind(self) -> DocumentKind {
        match self {
            Self::Article => DocumentKind::Article,
            Self::Profile => DocumentKind::Profile,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the stored draft kind is unknown")]
pub struct UnknownDraftKind;

impl TryFrom<String> for DraftKind {
    type Error = UnknownDraftKind;

    fn try_from(stored: String) -> Result<Self, Self::Error> {
        Self::parse(&stored).ok_or(UnknownDraftKind)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DraftTarget {
    NewArticle {
        slug: Option<ArticleSlug>,
        language: ContentLanguage,
        text_kind: TextKind,
    },
    Translation {
        source_revision_id: RevisionId,
        slug: Option<ArticleSlug>,
        language: ContentLanguage,
        text_kind: Option<TextKind>,
    },
    Article {
        article_id: ArticleId,
        base_revision_id: RevisionId,
    },
    Profile {
        base_revision_id: Option<ProfileRevisionId>,
        language: Option<ContentLanguage>,
    },
}

impl DraftTarget {
    pub fn kind(&self) -> DraftKind {
        match self {
            Self::NewArticle { .. } | Self::Translation { .. } | Self::Article { .. } => {
                DraftKind::Article
            }
            Self::Profile { .. } => DraftKind::Profile,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DraftChanges {
    pub base_revision_id: Option<Uuid>,
    pub slug: Option<ArticleSlug>,
    pub language: Option<ContentLanguage>,
    pub text_kind: Option<TextKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DraftTranslationSource {
    pub article_id: ArticleId,
    pub revision_id: RevisionId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftMetadata {
    pub id: DraftId,
    pub kind: DraftKind,
    pub version: DraftVersion,
    pub article_id: Option<ArticleId>,
    pub base_revision_id: Option<Uuid>,
    pub slug: Option<String>,
    pub language: ContentLanguage,
    pub text_kind: Option<TextKind>,
    pub translation_source: Option<DraftTranslationSource>,
    pub title: String,
    pub created_at: String,
    pub updated_at: String,
    pub redacted_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub metadata: DraftMetadata,
    pub licence_consent: ConsentStatus,
    pub redaction_generation: RedactionGeneration,
    pub document: Document,
    pub diagnostics: Vec<Diagnostic>,
    pub diagnostics_truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedDraft {
    pub metadata: DraftMetadata,
    pub licence_consent: ConsentStatus,
    pub diagnostics: Vec<Diagnostic>,
    pub diagnostics_truncated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DraftPublication {
    pub article_id: ArticleId,
    pub revision_id: RevisionId,
    pub replayed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PublishedDraft {
    Article {
        article_id: ArticleId,
        revision_id: RevisionId,
    },
    Profile {
        revision_id: ProfileRevisionId,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DraftFilter {
    pub kind: Option<DraftKind>,
    pub article: Option<ArticleId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DraftUsage {
    pub drafts: u64,
    pub stored_bytes: u64,
    pub draft_limit: u32,
    pub quota_bytes: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_positive_versions() {
        assert_eq!(DraftVersion::new(1), Some(DraftVersion::FIRST));
        assert_eq!(DraftVersion::new(0), None);
        assert_eq!(DraftVersion::new(-3), None);
    }
}
