// SPDX-License-Identifier: AGPL-3.0-only

use std::{collections::HashSet, time::Duration};

use rhemon_core::document::Document;
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    SearchEngineError, SearchIndexingError, SearchState,
    engine::{IndexHandle, IndexedArticle},
    entry::SearchEntry,
    index_repository::{self, SearchIndexRow},
    opensearch::OpenSearch,
    repository::{self, ArticleVersion, PublishedArticleRow},
};
use crate::articles::ArticleId;

const CHANGES_PER_CLAIM: i64 = 100;
const MAX_DOCUMENT_BYTES_PER_BATCH: usize = 4 * 1024 * 1024;
const LEASE: Duration = Duration::from_secs(60);
const FIRST_RETRY_DELAY: Duration = Duration::from_secs(30);
const LONGEST_RETRY_DELAY: Duration = Duration::from_secs(3600);

#[derive(Default)]
struct ExtractedArticles {
    indexable: Vec<IndexedArticle>,
    unreadable: Vec<ArticleVersion>,
}

struct Delivery {
    written: Vec<ArticleVersion>,
    postponed: Vec<ArticleVersion>,
}

pub(super) struct DeliveredBatch {
    pub(super) last_article: ArticleId,
    pub(super) written: Vec<ArticleVersion>,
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
    let indexes = list_writable_indexes(db, engine).await?;
    if indexes.is_empty() {
        repository::release_changed_articles(db, &claimed).await?;
        return Ok(false);
    }

    let mut after = None;
    loop {
        let batch = match deliver_articles(
            db,
            engine,
            &indexes,
            Some(&claimed),
            after,
            CHANGES_PER_CLAIM,
        )
        .await
        {
            Ok(Some(batch)) => batch,
            Ok(None) => return Ok(true),
            Err(error) => {
                repository::release_changed_articles(db, &claimed).await?;
                if let SearchIndexingError::Engine(error) = &error {
                    reconsider_build(db, error).await?;
                }
                return Err(error);
            }
        };
        after = Some(batch.last_article);
        if !repository::complete_changed_articles(db, &indexes, &batch.written).await? {
            repository::release_changed_articles(db, &claimed).await?;
            return Ok(true);
        }
    }
}

async fn reconsider_build(db: &PgPool, error: &SearchEngineError) -> Result<(), sqlx::Error> {
    match error {
        SearchEngineError::Blocked => {
            let indexes = index_repository::list_indexes(db).await?;
            let [build, _active] = indexes.as_slice() else {
                return index_repository::end_build_postponement(db).await;
            };
            tracing::error!(
                index = build.handle.name,
                "the search engine refuses changes; the new search index is given up"
            );
            index_repository::discard_index_build(db, build).await
        }
        SearchEngineError::MissingIndex
        | SearchEngineError::Busy
        | SearchEngineError::Failed { .. } => index_repository::end_build_postponement(db).await,
        _ => Ok(()),
    }
}

async fn list_writable_indexes(
    db: &PgPool,
    engine: &OpenSearch,
) -> Result<Vec<IndexHandle>, sqlx::Error> {
    let indexes = index_repository::list_indexes(db).await?;
    let is_writable =
        |index: &SearchIndexRow| engine.owns(&index.handle) && engine.supports(&index.handle);
    if !indexes.first().is_some_and(is_writable) {
        return Ok(Vec::new());
    }
    let (building, active): (Vec<_>, Vec<_>) = indexes
        .into_iter()
        .filter(is_writable)
        .partition(|index| index.is_building);
    Ok(active
        .into_iter()
        .chain(building)
        .map(|index| index.handle)
        .collect())
}

pub(super) async fn deliver_articles(
    db: &PgPool,
    engine: &OpenSearch,
    indexes: &[IndexHandle],
    selection: Option<&[Uuid]>,
    after: Option<ArticleId>,
    limit: i64,
) -> Result<Option<DeliveredBatch>, SearchIndexingError> {
    let articles = repository::load_published_articles(
        db,
        selection,
        after,
        limit,
        MAX_DOCUMENT_BYTES_PER_BATCH,
    )
    .await?;
    let Some(last_article) = articles.last().map(|article| article.article_id) else {
        return Ok(None);
    };
    let delivery = write_articles(engine, indexes, articles).await?;
    repository::postpone_articles(
        db,
        &delivery.postponed,
        FIRST_RETRY_DELAY,
        LONGEST_RETRY_DELAY,
    )
    .await?;
    Ok(Some(DeliveredBatch {
        last_article,
        written: delivery.written,
    }))
}

async fn write_articles(
    engine: &OpenSearch,
    indexes: &[IndexHandle],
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
