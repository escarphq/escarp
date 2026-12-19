// SPDX-License-Identifier: AGPL-3.0-only

mod engine;
mod entry;
mod excerpt;
mod handlers;
mod indexing;
mod opensearch;
mod query;
mod repository;
mod service;
mod terms;

pub use engine::{SearchEngineError, SearchEngineSetupError};
pub use excerpt::ExcerptSegment;
pub(super) use handlers::routes;
pub use indexing::{
    SearchIndexingError, adopt_search_index, index_changed_articles, maintain_search_index,
    rebuild_search_index, run_search_indexing,
};
pub use query::{
    ArticleSearch, ArticleSearchError, SearchCursor, SearchCursorError, SearchPageSize,
    SearchPageSizeError,
};
pub use service::{
    ArticleSearchPage, ArticleSearchResult, SearchArticlesError, SearchState, search_articles,
};
