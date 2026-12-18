// SPDX-License-Identifier: AGPL-3.0-only

mod caching;
mod errors;
mod handlers;
mod models;
mod repository;
mod responses;
mod service;
mod validation;

pub(crate) use handlers::routes;
pub use models::{
    ArticleId, ArticleLookup, ArticleRevision, PublishedRevision, RevisionAuthor, RevisionId,
    RevisionMetadata, RevisionPage, RevisionPageSize, RevisionPageSizeError,
};
pub use service::{
    CreateArticleError, FindArticleError, PublishRevisionError, StoredDocumentError,
    create_article, find_article, find_revision, list_revisions, publish_revision,
};
pub use validation::{
    ArticleSlug, ArticleSlugError, ArticleTitle, ArticleTitleError, RevisionSummary,
    RevisionSummaryError,
};
