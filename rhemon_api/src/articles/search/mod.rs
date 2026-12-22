// SPDX-License-Identifier: AGPL-3.0-only

mod changes;
mod engine;
mod entry;
mod excerpt;
mod handlers;
mod index_repository;
mod indexing;
mod maintenance;
mod opensearch;
mod pace;
mod query;
mod repository;
mod service;
mod terms;
mod verification;

pub use changes::index_changed_articles;
pub use engine::{SearchEngineError, SearchEngineSetupError};
pub use excerpt::ExcerptSegment;
pub(super) use handlers::routes;
pub use indexing::{SearchIndexingError, run_search_indexing};
pub use maintenance::{maintain_search_index, rebuild_search_index};
pub use query::{
    ArticleSearch, ArticleSearchError, SearchCursor, SearchCursorError, SearchPageSize,
    SearchPageSizeError,
};
pub(crate) use repository::search_indexing_backlog;
pub use service::{
    ArticleSearchPage, ArticleSearchResult, SearchArticlesError, SearchState, search_articles,
};
