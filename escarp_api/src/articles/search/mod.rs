// SPDX-License-Identifier: AGPL-3.0-only

mod entry;
mod excerpt;
mod handlers;
mod indexing;
mod query;
mod repository;
mod service;
mod terms;

pub(super) use entry::SearchEntry;
pub use excerpt::ExcerptSegment;
pub(super) use handlers::routes;
pub use indexing::{IndexingSummary, index_outdated_articles};
pub use query::{
    ArticleSearch, ArticleSearchError, SearchCursor, SearchCursorError, SearchPageSize,
    SearchPageSizeError,
};
pub(super) use repository::save_search_entry;
pub use service::{
    ArticleSearchPage, ArticleSearchResult, SearchArticlesError, SearchState, search_articles,
};
