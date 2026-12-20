// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt;

use rhemon_core::document::Document;
use serde::{Serialize, Serializer};
use uuid::Uuid;

use super::{ArticleSlug, ArticleTitle};
use crate::accounts::IdentityId;
use crate::content_language::ContentLanguage;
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArticleLookup {
    Id(ArticleId),
    Slug(ArticleSlug),
}

impl ArticleLookup {
    pub fn parse(input: &str) -> Option<Self> {
        if let Ok(uuid) = Uuid::try_parse(input) {
            return Some(Self::Id(ArticleId(uuid)));
        }
        ArticleSlug::parse(input).ok().map(Self::Slug)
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionMetadata {
    pub id: RevisionId,
    pub parent_id: Option<RevisionId>,
    pub author: RevisionAuthor,
    pub summary: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArticleRevision {
    pub article_id: ArticleId,
    pub slug: String,
    pub language: ContentLanguage,
    pub title: String,
    pub revision: RevisionMetadata,
    pub document: Document,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionPage {
    pub head_revision_id: RevisionId,
    pub language: ContentLanguage,
    pub title: String,
    pub revisions: Vec<RevisionMetadata>,
    pub next_cursor: Option<RevisionId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleSummary {
    pub article_id: ArticleId,
    pub slug: String,
    pub language: ContentLanguage,
    pub title: String,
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
    fn looks_up_articles_by_identifier_or_slug() {
        let id = Uuid::now_v7();

        assert_eq!(
            ArticleLookup::parse(&id.to_string()),
            Some(ArticleLookup::Id(ArticleId(id)))
        );
        assert_eq!(
            ArticleLookup::parse("rhemon"),
            Some(ArticleLookup::Slug(ArticleSlug::parse("rhemon").unwrap()))
        );
        assert_eq!(ArticleLookup::parse("Not A Slug"), None);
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
