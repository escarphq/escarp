// SPDX-License-Identifier: AGPL-3.0-only

use escarp_core::document::Document;
use serde::Serialize;
use uuid::Uuid;

use super::{ArticleSlug, ArticleTitle};
use crate::accounts::IdentityId;

const DEFAULT_REVISION_PAGE_SIZE: u8 = 50;
const MAX_REVISION_PAGE_SIZE: u8 = 100;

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
    pub title: String,
    pub revision: RevisionMetadata,
    pub document: Document,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionPage {
    pub revisions: Vec<RevisionMetadata>,
    pub next_cursor: Option<RevisionId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RevisionPageSize(u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("page size must be between 1 and 100")]
pub struct RevisionPageSizeError;

impl RevisionPageSize {
    pub fn new(size: u32) -> Result<Self, RevisionPageSizeError> {
        u8::try_from(size)
            .ok()
            .filter(|size| (1..=MAX_REVISION_PAGE_SIZE).contains(size))
            .map(Self)
            .ok_or(RevisionPageSizeError)
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

impl Default for RevisionPageSize {
    fn default() -> Self {
        Self(DEFAULT_REVISION_PAGE_SIZE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            ArticleLookup::parse("escarp"),
            Some(ArticleLookup::Slug(ArticleSlug::parse("escarp").unwrap()))
        );
        assert_eq!(ArticleLookup::parse("Not A Slug"), None);
    }

    #[test]
    fn bounds_the_revision_page_size() {
        assert_eq!(RevisionPageSize::default().get(), 50);
        assert_eq!(RevisionPageSize::new(100).unwrap().get(), 100);
        assert_eq!(RevisionPageSize::new(0), Err(RevisionPageSizeError));
        assert_eq!(RevisionPageSize::new(101), Err(RevisionPageSizeError));
    }
}
