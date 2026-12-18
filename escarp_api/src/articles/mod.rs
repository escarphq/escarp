// SPDX-License-Identifier: AGPL-3.0-only

mod caching;
mod errors;
mod handlers;
mod limits;
mod models;
mod repository;
mod responses;
mod service;
mod validation;

pub(crate) use handlers::routes;
pub use limits::{
    ArticleState, Publication, PublishingAllowanceError, PublishingLimitExceeded, PublishingLimits,
    check_publishing_allowance,
};
pub use models::{
    ArticleCursor, ArticleCursorError, ArticleId, ArticleLookup, ArticlePage, ArticleRevision,
    ArticleSummary, PageSize, PageSizeError, PublishedRevision, RandomArticle, RevisionAuthor,
    RevisionId, RevisionMetadata, RevisionPage,
};
pub use service::{
    CreateArticleError, FindArticleError, PublishRevisionError, StoredDocumentError,
    create_article, find_article, find_random_article, find_revision, list_articles,
    list_revisions, publish_revision,
};
pub use validation::{
    ArticleSlug, ArticleSlugError, ArticleTitle, ArticleTitleError, RevisionSummary,
    RevisionSummaryError,
};
