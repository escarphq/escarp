// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{Diagnostic, Document};
use serde::Serialize;
use uuid::Uuid;

use crate::articles::{ArticleId, ArticleSlug, RevisionId};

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
}

impl DraftKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Article => "article",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "article" => Some(Self::Article),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DraftTarget {
    NewArticle {
        slug: Option<ArticleSlug>,
    },
    Article {
        article_id: ArticleId,
        base_revision_id: RevisionId,
    },
}

impl DraftTarget {
    pub fn kind(&self) -> DraftKind {
        match self {
            Self::NewArticle { .. } | Self::Article { .. } => DraftKind::Article,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DraftChanges {
    pub base_revision_id: Option<RevisionId>,
    pub slug: Option<ArticleSlug>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftMetadata {
    pub id: DraftId,
    pub kind: DraftKind,
    pub version: DraftVersion,
    pub article_id: Option<ArticleId>,
    pub base_revision_id: Option<RevisionId>,
    pub slug: Option<String>,
    pub title: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub metadata: DraftMetadata,
    pub document: Document,
    pub diagnostics: Vec<Diagnostic>,
    pub diagnostics_truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedDraft {
    pub metadata: DraftMetadata,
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
