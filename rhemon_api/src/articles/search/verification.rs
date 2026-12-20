// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::PgPool;
use uuid::Uuid;

use super::{
    ArticleSearch, SearchEngineError, SearchIndexingError,
    changes::deliver_articles,
    engine::IndexHandle,
    index_repository::{self, SearchIndexRow},
    opensearch::OpenSearch,
    repository::{self, ArticleVersion},
};

const ARTICLES_PER_PAGE: i64 = 1_000;
const MAX_REPAIRS_PER_PAGE: usize = 3;
const MAX_SAMPLES: usize = 20;
const TOLERATED_HIDDEN_ARTICLES: usize = 10;
const ARTICLES_PER_TOLERATED_HIDDEN_ARTICLE: usize = 100;

pub(super) enum Verification {
    Complete { samples: Vec<Uuid> },
    Incomplete,
    HidesArticles { count: usize },
    OtherHistory,
    Superseded,
}

#[derive(Default)]
struct Comparison {
    missing: Vec<Uuid>,
    waiting: Vec<ArticleVersion>,
    is_ahead: bool,
}

pub(super) async fn verify_index(
    db: &PgPool,
    engine: &OpenSearch,
    build: &SearchIndexRow,
    active: Option<&SearchIndexRow>,
    lease: Duration,
) -> Result<Verification, SearchIndexingError> {
    let mut after = None;
    let mut samples = Vec::new();
    let mut is_complete = true;
    let mut articles = 0;
    let mut hidden = 0;
    loop {
        if !index_repository::renew_index_build(db, build, lease).await? {
            return Ok(Verification::Superseded);
        }
        let page = repository::list_article_versions(db, after, ARTICLES_PER_PAGE).await?;
        let Some(last) = page.last() else { break };
        after = Some(last.article_id);
        articles += page.len();

        let comparison = compare_and_repair(db, engine, &build.handle, &page).await?;
        if comparison.is_ahead {
            return Ok(Verification::OtherHistory);
        }
        is_complete &= comparison.missing.is_empty();
        if let Some(active) = active {
            hidden += count_current_articles(engine, &active.handle, &comparison.waiting).await?;
        }
        let free_samples = MAX_SAMPLES - samples.len();
        samples.extend(article_ids(&page).into_iter().take(free_samples));
    }
    if !is_complete {
        return Ok(Verification::Incomplete);
    }
    let tolerated = TOLERATED_HIDDEN_ARTICLES.max(articles / ARTICLES_PER_TOLERATED_HIDDEN_ARTICLE);
    if hidden > tolerated {
        return Ok(Verification::HidesArticles { count: hidden });
    }
    Ok(Verification::Complete { samples })
}

async fn compare_and_repair(
    db: &PgPool,
    engine: &OpenSearch,
    index: &IndexHandle,
    page: &[ArticleVersion],
) -> Result<Comparison, SearchIndexingError> {
    let mut comparison = compare_articles(db, engine, index, page).await?;
    for _ in 0..MAX_REPAIRS_PER_PAGE {
        if comparison.is_ahead || comparison.missing.is_empty() {
            break;
        }
        tracing::warn!(
            index = index.name,
            articles = comparison.missing.len(),
            "the new search index lacks articles; they are indexed again"
        );
        deliver_current_articles(db, engine, index, &comparison.missing).await?;
        comparison = compare_articles(db, engine, index, page).await?;
    }
    Ok(comparison)
}

async fn compare_articles(
    db: &PgPool,
    engine: &OpenSearch,
    index: &IndexHandle,
    page: &[ArticleVersion],
) -> Result<Comparison, SearchIndexingError> {
    let indexed = engine
        .find_versions(&index.name, &article_ids(page))
        .await?;
    let differing: Vec<Uuid> = page
        .iter()
        .filter(|article| {
            indexed.get(&article.article_id.as_uuid()) != Some(&article.search_version)
        })
        .map(|article| article.article_id.as_uuid())
        .collect();
    if differing.is_empty() {
        return Ok(Comparison::default());
    }

    let expected = repository::find_article_versions(db, &differing).await?;
    let waiting = repository::find_waiting_articles(db, &differing).await?;
    let indexed = engine.find_versions(&index.name, &differing).await?;
    let current = repository::find_article_versions(db, &differing).await?;
    let indexed_version =
        |article: &ArticleVersion| indexed.get(&article.article_id.as_uuid()).copied();

    let is_ahead = current
        .iter()
        .any(|article| indexed_version(article) > Some(article.search_version));
    let (waiting, missing): (Vec<_>, Vec<_>) = expected
        .into_iter()
        .filter(|article| indexed_version(article) < Some(article.search_version))
        .partition(|article| waiting.contains(&article.article_id.as_uuid()));
    Ok(Comparison {
        missing: article_ids(&missing),
        waiting,
        is_ahead,
    })
}

async fn deliver_current_articles(
    db: &PgPool,
    engine: &OpenSearch,
    index: &IndexHandle,
    articles: &[Uuid],
) -> Result<(), SearchIndexingError> {
    let mut after = None;
    while let Some(batch) = deliver_articles(
        db,
        engine,
        std::slice::from_ref(index),
        Some(articles),
        after,
        ARTICLES_PER_PAGE,
    )
    .await?
    {
        after = Some(batch.last_article);
    }
    Ok(())
}

async fn count_current_articles(
    engine: &OpenSearch,
    index: &IndexHandle,
    articles: &[ArticleVersion],
) -> Result<usize, SearchEngineError> {
    let indexed = match engine
        .find_versions(&index.name, &article_ids(articles))
        .await
    {
        Err(SearchEngineError::MissingIndex) => return Ok(0),
        other => other?,
    };
    Ok(articles
        .iter()
        .filter(|article| {
            indexed.get(&article.article_id.as_uuid()) == Some(&article.search_version)
        })
        .count())
}

pub(super) async fn finds_any_sample(
    db: &PgPool,
    engine: &OpenSearch,
    index: &IndexHandle,
    samples: &[Uuid],
) -> Result<bool, SearchIndexingError> {
    let mut is_untested = true;
    for article in repository::find_current_articles(db, samples).await? {
        let Ok(search) = ArticleSearch::parse(&article.title) else {
            continue;
        };
        is_untested = false;
        let hits = engine.search_articles(index, &search, None, 1).await?;
        if !hits.is_empty() {
            return Ok(true);
        }
    }
    Ok(is_untested)
}

fn article_ids(articles: &[ArticleVersion]) -> Vec<Uuid> {
    articles
        .iter()
        .map(|article| article.article_id.as_uuid())
        .collect()
}
