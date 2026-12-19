// SPDX-License-Identifier: AGPL-3.0-only

use std::{sync::Arc, time::Duration};

use sqlx::PgPool;
use tokio::{
    sync::{OwnedSemaphorePermit, Semaphore},
    time::timeout,
};

use super::{
    ArticleSearch, ExcerptSegment, SearchCursor, SearchPageSize, excerpt::create_excerpt,
    repository,
};
use crate::articles::ArticleId;

const MAX_CONCURRENT_SEARCHES: usize = 4;
const MAX_WAIT: Duration = Duration::from_secs(1);
const STATEMENT_TIMEOUT: &str = "3s";
const QUERY_CANCELED: &str = "57014";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleSearchResult {
    pub article_id: ArticleId,
    pub slug: String,
    pub title: String,
    pub updated_at: String,
    pub excerpt: Vec<ExcerptSegment>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArticleSearchPage {
    pub articles: Vec<ArticleSearchResult>,
    pub next_cursor: Option<SearchCursor>,
}

#[derive(Debug, thiserror::Error)]
pub enum SearchArticlesError {
    #[error("too many searches are running or the search took too long")]
    Busy,
    #[error(transparent)]
    Database(sqlx::Error),
}

impl From<sqlx::Error> for SearchArticlesError {
    fn from(error: sqlx::Error) -> Self {
        let canceled = error
            .as_database_error()
            .and_then(|error| error.code())
            .is_some_and(|code| code == QUERY_CANCELED);
        if canceled {
            Self::Busy
        } else {
            Self::Database(error)
        }
    }
}

pub struct SearchState {
    searches: Arc<Semaphore>,
}

impl Default for SearchState {
    fn default() -> Self {
        Self {
            searches: Arc::new(Semaphore::new(MAX_CONCURRENT_SEARCHES)),
        }
    }
}

impl SearchState {
    pub(super) async fn begin_search(&self) -> Result<OwnedSemaphorePermit, SearchArticlesError> {
        timeout(MAX_WAIT, Arc::clone(&self.searches).acquire_owned())
            .await
            .ok()
            .and_then(Result::ok)
            .ok_or(SearchArticlesError::Busy)
    }
}

pub async fn search_articles(
    db: &PgPool,
    search: &ArticleSearch,
    after: Option<SearchCursor>,
    page_size: SearchPageSize,
) -> Result<ArticleSearchPage, SearchArticlesError> {
    let mut transaction = db.begin().await?;
    repository::configure_search_transaction(&mut transaction, STATEMENT_TIMEOUT).await?;
    let mut rows = repository::search_articles(
        &mut transaction,
        search,
        after,
        i64::from(page_size.get()) + 1,
    )
    .await?;
    transaction.commit().await?;

    let page_size = usize::from(page_size.get());
    let has_more = rows.len() > page_size;
    rows.truncate(page_size);
    let next_cursor = rows.last().filter(|_| has_more).map(|last| SearchCursor {
        tier: last.tier,
        rank: last.rank,
        article_id: last.article_id.as_uuid(),
    });
    Ok(ArticleSearchPage {
        articles: rows
            .into_iter()
            .map(|row| ArticleSearchResult {
                article_id: row.article_id,
                slug: row.slug,
                title: row.title,
                updated_at: row.updated_at,
                excerpt: create_excerpt(&row.body_text, search),
            })
            .collect(),
        next_cursor,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn rejects_searches_beyond_the_concurrency_after_waiting() {
        let state = SearchState::default();
        let mut running = Vec::new();
        for _ in 0..MAX_CONCURRENT_SEARCHES {
            running.push(state.begin_search().await.unwrap());
        }

        assert!(matches!(
            state.begin_search().await,
            Err(SearchArticlesError::Busy)
        ));
        running.pop();
        assert!(state.begin_search().await.is_ok());
    }
}
