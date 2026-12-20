// SPDX-License-Identifier: AGPL-3.0-only

use std::{collections::HashSet, sync::Arc, time::Duration};

use rhemon_core::document::Document;
use sqlx::PgPool;
use tokio::task::JoinError;

use super::{
    SearchEngineError, SearchState,
    engine::IndexedArticle,
    entry::SearchEntry,
    opensearch::OpenSearch,
    repository::{self, ArticleVersion, PublishedArticleRow, SearchIndexRow},
};

const CHANGES_PER_CLAIM: i64 = 100;
const ARTICLES_PER_BATCH: i64 = 500;
const MAX_DOCUMENT_BYTES_PER_BATCH: usize = 4 * 1024 * 1024;
const LEASE: Duration = Duration::from_secs(60);
const CHANGE_POLL_INTERVAL: Duration = Duration::from_secs(1);
const MAINTENANCE_INTERVAL: Duration = Duration::from_secs(30);
const RETIRED_INDEX_GRACE_PERIOD: Duration = Duration::from_secs(60);
const FIRST_RETRY_DELAY: Duration = Duration::from_secs(30);
const LONGEST_RETRY_DELAY: Duration = Duration::from_secs(3600);
const FIRST_ERROR_BACKOFF: Duration = Duration::from_secs(1);
const LONGEST_ERROR_BACKOFF: Duration = Duration::from_secs(30);

#[derive(Debug, thiserror::Error)]
pub enum SearchIndexingError {
    #[error("no search provider is configured")]
    NotConfigured,
    #[error(transparent)]
    Engine(#[from] SearchEngineError),
    #[error("a database operation failed: {0}")]
    Database(#[from] sqlx::Error),
    #[error("reading articles for the search index failed: {0}")]
    Extraction(#[from] JoinError),
}

#[derive(Default)]
struct ExtractedArticles {
    indexable: Vec<IndexedArticle>,
    unreadable: Vec<ArticleVersion>,
}

struct Delivery {
    written: Vec<ArticleVersion>,
    postponed: Vec<ArticleVersion>,
}

pub async fn run_search_indexing(db: PgPool, search: Arc<SearchState>) {
    if search.engine().is_ok() {
        tokio::join!(
            index_changes_continuously(&db, &search),
            maintain_index_continuously(&db, &search)
        );
    }
}

async fn index_changes_continuously(db: &PgPool, search: &SearchState) {
    let mut backoff = FIRST_ERROR_BACKOFF;
    loop {
        match index_changed_articles(db, search).await {
            Ok(progressed) => {
                backoff = FIRST_ERROR_BACKOFF;
                if !progressed {
                    tokio::time::sleep(CHANGE_POLL_INTERVAL).await;
                }
            }
            Err(error) => {
                tracing::error!(%error, "updating the search index failed");
                tokio::time::sleep(backoff).await;
                backoff = (backoff * 2).min(LONGEST_ERROR_BACKOFF);
            }
        }
    }
}

async fn maintain_index_continuously(db: &PgPool, search: &SearchState) {
    let mut adopted = false;
    let mut backoff = FIRST_ERROR_BACKOFF;
    loop {
        let result = if adopted {
            maintain_search_index(db, search).await
        } else {
            adopt_search_index(db, search).await.map(|()| {
                adopted = true;
                true
            })
        };
        match result {
            Ok(progressed) => {
                backoff = FIRST_ERROR_BACKOFF;
                if !progressed {
                    tokio::time::sleep(MAINTENANCE_INTERVAL).await;
                }
            }
            Err(error) => {
                tracing::error!(%error, "maintaining the search index failed");
                tokio::time::sleep(backoff).await;
                backoff = (backoff * 2).min(LONGEST_ERROR_BACKOFF);
            }
        }
    }
}

pub async fn adopt_search_index(
    db: &PgPool,
    search: &SearchState,
) -> Result<(), SearchIndexingError> {
    let engine = search.engine()?;
    let name = engine.generate_index_name();
    repository::adopt_index_structure(db, &name, engine.structure()).await?;
    Ok(())
}

pub async fn rebuild_search_index(
    db: &PgPool,
    search: &SearchState,
) -> Result<(), SearchIndexingError> {
    let engine = search.engine()?;
    let name = engine.generate_index_name();
    repository::start_index(db, &name, engine.structure()).await?;
    Ok(())
}

pub async fn index_changed_articles(
    db: &PgPool,
    search: &SearchState,
) -> Result<bool, SearchIndexingError> {
    let engine = search.engine()?;
    let claimed = repository::claim_changed_articles(db, CHANGES_PER_CLAIM, LEASE).await?;
    if claimed.is_empty() {
        return Ok(false);
    }
    let indexes = repository::list_writable_indexes(db, engine.structure()).await?;
    if indexes.is_empty() {
        repository::release_changed_articles(db, &claimed).await?;
        return Ok(false);
    }

    let mut after = None;
    loop {
        let articles = repository::load_published_articles(
            db,
            Some(&claimed),
            after,
            CHANGES_PER_CLAIM,
            MAX_DOCUMENT_BYTES_PER_BATCH,
        )
        .await?;
        let Some(last) = articles.last() else {
            return Ok(true);
        };
        after = Some(last.article_id);
        match deliver(engine, &indexes, articles).await {
            Ok(delivery) => {
                postpone(db, &delivery.postponed).await?;
                if !repository::complete_changed_articles(db, &indexes, &delivery.written).await? {
                    repository::release_changed_articles(db, &claimed).await?;
                    return Ok(true);
                }
            }
            Err(error) => {
                repository::release_changed_articles(db, &claimed).await?;
                return Err(error);
            }
        }
    }
}

pub async fn maintain_search_index(
    db: &PgPool,
    search: &SearchState,
) -> Result<bool, SearchIndexingError> {
    let engine = search.engine()?;
    delete_retired_indexes(db, engine).await?;
    let Some(index) = repository::find_newest_index(db).await? else {
        adopt_search_index(db, search).await?;
        return Ok(true);
    };
    if index.structure != engine.structure() {
        return Ok(false);
    }
    if index.is_building {
        build_next_batch(db, engine, &index).await
    } else {
        replace_inconsistent_index(db, engine, &index).await
    }
}

async fn delete_retired_indexes(
    db: &PgPool,
    engine: &OpenSearch,
) -> Result<(), SearchIndexingError> {
    for name in repository::list_deletable_indexes(db, RETIRED_INDEX_GRACE_PERIOD).await? {
        match engine.delete_index(&name).await {
            Ok(()) => repository::forget_index(db, &name).await?,
            Err(error) => {
                tracing::warn!(%error, index = name, "failed to delete a retired search index");
            }
        }
    }
    Ok(())
}

async fn build_next_batch(
    db: &PgPool,
    engine: &OpenSearch,
    index: &SearchIndexRow,
) -> Result<bool, SearchIndexingError> {
    let Some(build) = repository::claim_index_build(db, &index.name, LEASE).await? else {
        return Ok(false);
    };
    match continue_build(db, engine, &build).await {
        Ok(()) => Ok(true),
        Err(SearchIndexingError::Engine(SearchEngineError::MissingIndex)) => {
            tracing::warn!(
                index = build.name,
                "the unfinished search index is missing and is built again"
            );
            repository::restart_index_build(db, &build, &engine.generate_index_name()).await?;
            Ok(true)
        }
        Err(error) => {
            repository::release_index_build(db, &build.name).await?;
            Err(error)
        }
    }
}

async fn continue_build(
    db: &PgPool,
    engine: &OpenSearch,
    build: &SearchIndexRow,
) -> Result<(), SearchIndexingError> {
    if build.last_article_id.is_none() {
        engine.create_index(&build.name).await?;
        tracing::info!(index = build.name, "building a search index");
    }
    let articles = repository::load_published_articles(
        db,
        None,
        build.last_article_id,
        ARTICLES_PER_BATCH,
        MAX_DOCUMENT_BYTES_PER_BATCH,
    )
    .await?;
    let Some(last) = articles.last().map(|article| article.article_id) else {
        return finish_build(db, engine, build).await;
    };
    let delivery = deliver(engine, std::slice::from_ref(&build.name), articles).await?;
    postpone(db, &delivery.postponed).await?;
    let highest = highest_version(&delivery.written);
    repository::save_index_progress(db, build, last, highest).await?;
    Ok(())
}

async fn finish_build(
    db: &PgPool,
    engine: &OpenSearch,
    build: &SearchIndexRow,
) -> Result<(), SearchIndexingError> {
    if engine.find_highest_version(&build.name).await? < build.indexed_version {
        return Err(SearchEngineError::MissingIndex.into());
    }
    let replaced = engine.activate_index(&build.name).await?;
    repository::activate_index(db, build, &replaced).await?;
    tracing::info!(index = build.name, "search index is active");
    Ok(())
}

async fn replace_inconsistent_index(
    db: &PgPool,
    engine: &OpenSearch,
    index: &SearchIndexRow,
) -> Result<bool, SearchIndexingError> {
    let highest = match engine.find_highest_version(&index.name).await {
        Ok(highest) => highest,
        Err(SearchEngineError::MissingIndex) => {
            tracing::warn!(index = index.name, "the search index is missing");
            repository::retire_index(db, &index.name).await?;
            return Ok(true);
        }
        Err(error) => return Err(error.into()),
    };
    let last_version = repository::find_last_search_version(db).await?;
    let is_consistent = index.indexed_version <= highest
        && highest <= last_version
        && engine.is_active_index(&index.name).await?;
    if is_consistent {
        return Ok(false);
    }
    tracing::warn!(
        index = index.name,
        "the search index does not match the database and is rebuilt"
    );
    let name = engine.generate_index_name();
    repository::replace_index(db, index, &name, engine.structure()).await?;
    Ok(true)
}

async fn deliver(
    engine: &OpenSearch,
    indexes: &[String],
    articles: Vec<PublishedArticleRow>,
) -> Result<Delivery, SearchIndexingError> {
    let extracted = tokio::task::spawn_blocking(move || extract_articles(articles)).await?;
    let mut rejected = HashSet::new();
    for index in indexes {
        for article in engine.write_articles(index, &extracted.indexable).await? {
            tracing::error!(
                article_id = %article.article_id.as_uuid(),
                reason = article.reason,
                "the search engine rejected an article"
            );
            rejected.insert(article.article_id.as_uuid());
        }
    }
    let (postponed, written): (Vec<_>, Vec<_>) = extracted
        .indexable
        .iter()
        .map(|article| ArticleVersion {
            article_id: article.article_id,
            search_version: article.search_version,
        })
        .partition(|article| rejected.contains(&article.article_id.as_uuid()));
    Ok(Delivery {
        written,
        postponed: [extracted.unreadable, postponed].concat(),
    })
}

fn extract_articles(articles: Vec<PublishedArticleRow>) -> ExtractedArticles {
    let mut extracted = ExtractedArticles::default();
    for article in articles {
        match Document::from_slice(article.document.as_bytes()) {
            Ok(document) => extracted.indexable.push(IndexedArticle {
                article_id: article.article_id,
                search_version: article.search_version,
                language: article.language,
                entry: SearchEntry::from_document(&document),
            }),
            Err(error) => {
                tracing::error!(
                    revision_id = %article.revision_id.as_uuid(),
                    code = error.code().as_str(),
                    "an article cannot be indexed for search"
                );
                extracted.unreadable.push(ArticleVersion {
                    article_id: article.article_id,
                    search_version: article.search_version,
                });
            }
        }
    }
    extracted
}

async fn postpone(db: &PgPool, articles: &[ArticleVersion]) -> Result<(), sqlx::Error> {
    repository::postpone_articles(db, articles, FIRST_RETRY_DELAY, LONGEST_RETRY_DELAY).await
}

fn highest_version(articles: &[ArticleVersion]) -> i64 {
    articles
        .iter()
        .map(|article| article.search_version)
        .max()
        .unwrap_or_default()
}
