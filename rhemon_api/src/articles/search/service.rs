// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use sqlx::PgPool;
use tokio::{
    sync::{OwnedSemaphorePermit, Semaphore},
    time::timeout,
};
use uuid::Uuid;

use super::{
    ArticleSearch, ExcerptSegment, SearchCursor, SearchEngineError, SearchEngineSetupError,
    SearchIndexingError, SearchPageSize,
    engine::{IndexHandle, SearchHit},
    excerpt::create_excerpt,
    index_repository,
    opensearch::OpenSearch,
    repository,
};
use crate::{
    articles::{ArticleId, TextKind},
    config::SearchConfig,
    content_language::ContentLanguage,
};

const MAX_CONCURRENT_SEARCHES: usize = 8;
const MAX_WAIT: Duration = Duration::from_secs(1);
const MAX_SEARCH_ROUNDS: usize = 5;
const MAX_SEARCH_DURATION: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleSearchResult {
    pub article_id: ArticleId,
    pub slug: String,
    pub language: ContentLanguage,
    pub text_kind: TextKind,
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
    #[error("no search provider is configured")]
    NotConfigured,
    #[error("too many searches are running or the search took too long")]
    Busy,
    #[error("no usable search index exists yet")]
    NotReady,
    #[error("the search index is outdated")]
    Outdated,
    #[error(transparent)]
    Engine(SearchEngineError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<SearchEngineError> for SearchArticlesError {
    fn from(error: SearchEngineError) -> Self {
        match error {
            SearchEngineError::Busy => Self::Busy,
            other => Self::Engine(other),
        }
    }
}

pub(super) struct NotConfigured;

impl From<NotConfigured> for SearchArticlesError {
    fn from(_: NotConfigured) -> Self {
        Self::NotConfigured
    }
}

impl From<NotConfigured> for SearchIndexingError {
    fn from(_: NotConfigured) -> Self {
        Self::NotConfigured
    }
}

pub struct SearchState {
    engine: Option<OpenSearch>,
    searches: Arc<Semaphore>,
    is_index_verified: AtomicBool,
    is_history_compared: AtomicBool,
}

impl Default for SearchState {
    fn default() -> Self {
        Self {
            engine: None,
            searches: Arc::new(Semaphore::new(MAX_CONCURRENT_SEARCHES)),
            is_index_verified: AtomicBool::new(false),
            is_history_compared: AtomicBool::new(false),
        }
    }
}

impl SearchState {
    pub fn new(config: &SearchConfig) -> Result<Self, SearchEngineSetupError> {
        let engine = match config {
            SearchConfig::Disabled => None,
            SearchConfig::OpenSearch(config) => Some(OpenSearch::new(config)?),
        };
        Ok(Self {
            engine,
            ..Self::default()
        })
    }

    pub fn is_configured(&self) -> bool {
        self.engine.is_some()
    }

    pub(super) fn engine(&self) -> Result<&OpenSearch, NotConfigured> {
        self.engine.as_ref().ok_or(NotConfigured)
    }

    pub(super) fn is_index_verified(&self) -> bool {
        self.is_index_verified.load(Ordering::Acquire)
    }

    pub(super) fn mark_index_verified(&self) {
        self.is_index_verified.store(true, Ordering::Release);
    }

    pub(super) fn is_history_compared(&self) -> bool {
        self.is_history_compared.load(Ordering::Acquire)
    }

    pub(super) fn mark_history_compared(&self) {
        self.is_history_compared.store(true, Ordering::Release);
    }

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
    state: &SearchState,
    search: &ArticleSearch,
    after: Option<SearchCursor>,
    page_size: SearchPageSize,
) -> Result<ArticleSearchPage, SearchArticlesError> {
    let engine = state.engine()?;
    if !state.is_index_verified() {
        return Err(SearchArticlesError::NotReady);
    }
    let index = index_repository::list_searchable_indexes(db)
        .await?
        .into_iter()
        .find(|index| engine.supports(index))
        .ok_or(SearchArticlesError::NotReady)?;
    timeout(
        MAX_SEARCH_DURATION,
        search_index(db, engine, &index, search, after, page_size),
    )
    .await
    .map_err(|_| SearchArticlesError::Busy)?
}

async fn search_index(
    db: &PgPool,
    engine: &OpenSearch,
    index: &IndexHandle,
    search: &ArticleSearch,
    after: Option<SearchCursor>,
    page_size: SearchPageSize,
) -> Result<ArticleSearchPage, SearchArticlesError> {
    let page_size = usize::from(page_size.get());
    let wanted = page_size + 1;
    let mut found: Vec<(SearchCursor, ArticleSearchResult)> = Vec::new();
    let mut position = after;

    for _ in 0..MAX_SEARCH_ROUNDS {
        let hits = engine
            .search_articles(index, search, position, wanted)
            .await?;
        let is_last_round = hits.len() < wanted;
        position = hits.last().map(cursor_of).or(position);
        found.extend(select_current_articles(db, search, hits).await?);
        if found.len() > page_size {
            found.truncate(page_size);
            position = found.last().map(|(cursor, _)| *cursor);
            return Ok(create_page(found, position));
        }
        if is_last_round {
            return Ok(create_page(found, None));
        }
    }
    if found.is_empty() {
        return Err(SearchArticlesError::Outdated);
    }
    Ok(create_page(found, position))
}

async fn select_current_articles(
    db: &PgPool,
    search: &ArticleSearch,
    hits: Vec<SearchHit>,
) -> Result<Vec<(SearchCursor, ArticleSearchResult)>, sqlx::Error> {
    if hits.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<Uuid> = hits.iter().map(|hit| hit.article_id).collect();
    let mut current: HashMap<Uuid, _> = repository::find_current_articles(db, &ids)
        .await?
        .into_iter()
        .map(|article| (article.article_id.as_uuid(), article))
        .collect();
    Ok(hits
        .into_iter()
        .filter_map(|hit| {
            let article = current
                .remove(&hit.article_id)
                .filter(|article| article.search_version == hit.search_version)?;
            let result = ArticleSearchResult {
                article_id: article.article_id,
                slug: article.slug,
                language: ContentLanguage::from_stored(&article.language),
                text_kind: TextKind::from_stored(&article.text_kind),
                title: article.title,
                updated_at: article.updated_at,
                excerpt: create_excerpt(&hit.body_text, search),
            };
            Some((cursor_of(&hit), result))
        })
        .collect())
}

fn cursor_of(hit: &SearchHit) -> SearchCursor {
    SearchCursor {
        rank: hit.rank,
        article_id: hit.article_id,
    }
}

fn create_page(
    found: Vec<(SearchCursor, ArticleSearchResult)>,
    next_cursor: Option<SearchCursor>,
) -> ArticleSearchPage {
    ArticleSearchPage {
        articles: found.into_iter().map(|(_, article)| article).collect(),
        next_cursor,
    }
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
