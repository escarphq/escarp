// SPDX-License-Identifier: AGPL-3.0-only

mod errors;
mod handlers;
mod languages;
mod limits;
mod models;
mod repository;
mod responses;
mod search;
mod service;
mod validation;

pub(crate) use errors::{reject_document, reject_request_body};
pub(crate) use handlers::{MAX_WRITE_REQUEST_BYTES, respond_published, routes};
pub use languages::{
    ArticleLanguageChange, ArticleLanguageChangeId, ArticleLanguageChangePage,
    ChangeArticleLanguageError, change_article_language, list_article_language_changes,
};
pub use limits::{
    ArticleState, Publication, PublishingAllowanceError, PublishingLimitExceeded, PublishingLimits,
    check_publishing_allowance,
};
pub use models::{
    ArticleCursor, ArticleCursorError, ArticleId, ArticleLookup, ArticlePage, ArticleRevision,
    ArticleSummary, PageSize, PageSizeError, PublishedRevision, RandomArticle, RevisionAuthor,
    RevisionId, RevisionMetadata, RevisionPage,
};
pub use search::{
    ArticleSearch, ArticleSearchError, ArticleSearchPage, ArticleSearchResult, ExcerptSegment,
    SearchArticlesError, SearchCursor, SearchCursorError, SearchEngineError,
    SearchEngineSetupError, SearchIndexingError, SearchPageSize, SearchPageSizeError, SearchState,
    adopt_search_index, index_changed_articles, maintain_search_index, rebuild_search_index,
    run_search_indexing, search_articles,
};
pub use service::{
    CreateArticleError, FindArticleError, PublishRevisionError, StoredDocumentError,
    create_article, find_article, find_random_article, find_revision, list_articles,
    list_revisions, publish_revision,
};
pub(crate) use service::{create_article_in_transaction, publish_revision_in_transaction};
pub use validation::{
    ArticleSlug, ArticleSlugError, ArticleTitle, ArticleTitleError, RevisionSummary,
    RevisionSummaryError,
};
