// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use sqlx::PgPool;
use tokio::task::JoinError;

use super::{
    SearchEngineError, SearchState, changes::index_changed_articles, index_repository,
    maintenance::maintain_search_index,
};

const CHANGE_POLL_INTERVAL: Duration = Duration::from_secs(1);
const MAINTENANCE_INTERVAL: Duration = Duration::from_secs(30);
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
        if !search.is_index_verified() {
            tokio::time::sleep(CHANGE_POLL_INTERVAL).await;
            continue;
        }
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
    let mut backoff = FIRST_ERROR_BACKOFF;
    loop {
        let started = Instant::now();
        match maintain_search_index(db, search).await {
            Ok(progressed) => {
                let worked = started.elapsed();
                backoff = FIRST_ERROR_BACKOFF;
                if !progressed {
                    tokio::time::sleep(MAINTENANCE_INTERVAL).await;
                } else if serves_searches(db, search).await {
                    tokio::time::sleep(worked).await;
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

async fn serves_searches(db: &PgPool, search: &SearchState) -> bool {
    let Ok(engine) = search.engine() else {
        return false;
    };
    index_repository::find_active_index(db)
        .await
        .is_ok_and(|active| active.is_some_and(|index| engine.supports(&index.structure)))
}
