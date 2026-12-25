// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt;

use rhemon_core::document::Document;
use serde::{Serialize, Serializer};
use uuid::Uuid;

use super::{ArticleSlug, ArticleTitle, RedactionGeneration, TextKind};
use crate::accounts::{IdentityId, IdentityKind};
use crate::content_language::ContentLanguage;
use crate::licences::LicenceReference;
use crate::pagination::TimestampCursor;
pub use crate::pagination::{PageSize, PageSizeError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct ArticleId(Uuid);

impl ArticleId {
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl From<Uuid> for ArticleId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct RevisionId(Uuid);

impl RevisionId {
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl From<Uuid> for RevisionId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ArticleReference {
    pub id: ArticleId,
    pub language: ContentLanguage,
    pub slug: String,
    pub title: String,
    pub title_redacted: bool,
    pub text_kind: TextKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArticleLookup {
    Id(ArticleId),
    Address {
        language: ContentLanguage,
        slug: ArticleSlug,
    },
}

impl ArticleLookup {
    pub fn parse(input: &str) -> Option<Self> {
        if let Ok(uuid) = Uuid::try_parse(input) {
            return Some(Self::Id(ArticleId(uuid)));
        }
        let (language, slug) = match input.split_once(':') {
            Some((language, slug)) => (ContentLanguage::parse(language).ok()?, slug),
            None => (ContentLanguage::UNDETERMINED, input),
        };
        let slug = ArticleSlug::parse(slug).ok()?;
        Some(Self::Address { language, slug })
    }

    pub(super) fn is_address(&self, language: ContentLanguage, slug: &str) -> bool {
        match self {
            Self::Id(_) => false,
            Self::Address {
                language: requested_language,
                slug: requested_slug,
            } => *requested_language == language && requested_slug.as_str() == slug,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedRevision {
    pub article_id: ArticleId,
    pub revision_id: RevisionId,
    pub parent_id: Option<RevisionId>,
    pub title: ArticleTitle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionAuthor {
    pub id: IdentityId,
    pub username: String,
    pub kind: IdentityKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionMetadata {
    pub id: RevisionId,
    pub parent_id: Option<RevisionId>,
    pub author: RevisionAuthor,
    pub summary: String,
    pub created_at: String,
    pub restored_from: Option<RestoredFrom>,
    pub reverted_revision_id: Option<RevisionId>,
    pub licence: Option<LicenceReference>,
    pub redacted_at: Option<String>,
    pub summary_redacted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoredFrom {
    pub revision_id: RevisionId,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArticleRevision {
    pub article_id: ArticleId,
    pub slug: String,
    pub language: ContentLanguage,
    pub text_kind: TextKind,
    pub title: String,
    pub title_redacted: bool,
    pub translation_source: Option<TranslationSource>,
    pub revision: RevisionMetadata,
    pub document: Document,
    pub redaction_generation: RedactionGeneration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranslationSource {
    pub article_id: ArticleId,
    pub revision_id: RevisionId,
    pub language: ContentLanguage,
    pub slug: String,
    pub title: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionPage {
    pub article_id: ArticleId,
    pub slug: String,
    pub head_revision_id: RevisionId,
    pub language: ContentLanguage,
    pub text_kind: TextKind,
    pub title: String,
    pub title_redacted: bool,
    pub revisions: Vec<RevisionMetadata>,
    pub next_cursor: Option<RevisionId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleSummary {
    pub article_id: ArticleId,
    pub slug: String,
    pub language: ContentLanguage,
    pub text_kind: TextKind,
    pub title: String,
    pub title_redacted: bool,
    pub created_at: String,
    pub updated_at: String,
    pub revision: RevisionMetadata,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticlePage {
    pub articles: Vec<ArticleSummary>,
    pub next_cursor: Option<ArticleCursor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RandomArticle {
    pub article_id: ArticleId,
    pub slug: String,
    pub language: ContentLanguage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArticleCursor {
    pub(super) updated_at_micros: i64,
    pub(super) article_id: ArticleId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("cursor must be a value returned as next_cursor")]
pub struct ArticleCursorError;

impl ArticleCursor {
    pub fn parse(input: &str) -> Result<Self, ArticleCursorError> {
        let cursor = TimestampCursor::parse(input).ok_or(ArticleCursorError)?;
        Ok(Self {
            updated_at_micros: cursor.micros,
            article_id: ArticleId(cursor.id),
        })
    }
}

impl fmt::Display for ArticleCursor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        TimestampCursor {
            micros: self.updated_at_micros,
            id: self.article_id.0,
        }
        .fmt(formatter)
    }
}

impl Serialize for ArticleCursor {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pagination::MAX_CURSOR_TIMESTAMP_MICROS;

    #[test]
    fn generates_time_ordered_version_7_identifiers() {
        let first = RevisionId::generate();
        let second = RevisionId::generate();

        assert_eq!(first.as_uuid().get_version_num(), 7);
        assert_eq!(ArticleId::generate().as_uuid().get_version_num(), 7);
        assert!(first < second);
    }

    #[test]
    fn looks_up_articles_by_identifier_or_address() {
        let id = Uuid::now_v7();

        assert_eq!(
            ArticleLookup::parse(&id.to_string()),
            Some(ArticleLookup::Id(ArticleId(id)))
        );
        for (input, language) in [
            ("rhemon", "und"),
            ("und:rhemon", "und"),
            ("de:rhemon", "de"),
            ("DE-at:rhemon", "de-AT"),
        ] {
            assert_eq!(
                ArticleLookup::parse(input),
                Some(ArticleLookup::Address {
                    language: ContentLanguage::parse(language).unwrap(),
                    slug: ArticleSlug::parse("rhemon").unwrap(),
                }),
                "{input}"
            );
        }
        for input in [
            "Not A Slug",
            "xx:rhemon",
            ":rhemon",
            "de:",
            "de:Rhemon",
            "de:at:rhemon",
            &format!("de:{id}"),
        ] {
            assert_eq!(ArticleLookup::parse(input), None, "{input}");
        }
    }

    #[test]
    fn recognizes_only_the_current_address() {
        let german = ContentLanguage::parse("de").unwrap();
        for (input, current) in [
            ("de:rhemon", true),
            ("rhemon", false),
            ("en:rhemon", false),
            ("de:other", false),
            (&Uuid::now_v7().to_string(), false),
        ] {
            assert_eq!(
                ArticleLookup::parse(input)
                    .unwrap()
                    .is_address(german, "rhemon"),
                current,
                "{input}"
            );
        }
    }

    #[test]
    fn round_trips_article_cursors() {
        let cursor = ArticleCursor {
            updated_at_micros: 1_797_552_000_123_456,
            article_id: ArticleId::generate(),
        };

        assert_eq!(ArticleCursor::parse(&cursor.to_string()), Ok(cursor));
    }

    #[test]
    fn rejects_malformed_article_cursors() {
        let id = Uuid::now_v7().simple();
        for input in [
            String::new(),
            "1797552000123456".to_owned(),
            format!("{id}"),
            format!(".{id}"),
            format!("-1.{id}"),
            format!("{MAX_CURSOR_TIMESTAMP_MICROS}.{id}"),
            format!("9223372036854775808.{id}"),
            format!("1.5.{id}"),
            "1797552000123456.not-an-identifier".to_owned(),
        ] {
            assert_eq!(
                ArticleCursor::parse(&input),
                Err(ArticleCursorError),
                "{input}"
            );
        }
    }
}
