// SPDX-License-Identifier: AGPL-3.0-only

use escarp_core::document::Document;
use futures_util::{StreamExt, TryStreamExt, stream};
use sqlx::PgPool;

use super::{SearchEntry, repository};
use crate::articles::ArticleId;

const ARTICLES_PER_BATCH: i64 = 500;
const CONCURRENT_ARTICLES: usize = 4;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct IndexingSummary {
    pub indexed: u64,
    pub unreadable: u64,
}

enum IndexingOutcome {
    Indexed,
    Unreadable,
    AlreadyCurrent,
}

pub async fn index_outdated_articles(db: &PgPool) -> Result<IndexingSummary, sqlx::Error> {
    let mut summary = IndexingSummary::default();
    let mut after = None;
    loop {
        let articles = repository::list_outdated_articles(db, after, ARTICLES_PER_BATCH).await?;
        let Some(&last) = articles.last() else {
            return Ok(summary);
        };
        let mut outcomes = stream::iter(articles)
            .map(|article| index_article(db, article))
            .buffer_unordered(CONCURRENT_ARTICLES);
        while let Some(outcome) = outcomes.try_next().await? {
            match outcome {
                IndexingOutcome::Indexed => summary.indexed += 1,
                IndexingOutcome::Unreadable => summary.unreadable += 1,
                IndexingOutcome::AlreadyCurrent => {}
            }
        }
        tracing::info!(indexed = summary.indexed, "search index updated");
        after = Some(last);
    }
}

async fn index_article(db: &PgPool, article: ArticleId) -> Result<IndexingOutcome, sqlx::Error> {
    let mut transaction = db.begin().await?;
    let Some(outdated) = repository::lock_article_for_indexing(&mut transaction, article).await?
    else {
        return Ok(IndexingOutcome::AlreadyCurrent);
    };
    let document = match Document::from_value(outdated.document) {
        Ok(document) => document,
        Err(error) => {
            tracing::error!(
                revision_id = %outdated.revision_id.as_uuid(),
                code = error.code().as_str(),
                "article cannot be indexed for search"
            );
            return Ok(IndexingOutcome::Unreadable);
        }
    };
    let entry = SearchEntry::from_document(&document);
    repository::save_search_entry(&mut transaction, article, outdated.revision_id, &entry).await?;
    sqlx::query("SET LOCAL synchronous_commit = off")
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(IndexingOutcome::Indexed)
}
