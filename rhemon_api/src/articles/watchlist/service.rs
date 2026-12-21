// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::{PgConnection, PgPool};

use super::repository;
use crate::{
    accounts::IdentityId,
    articles::{
        ArticleId, ArticleLookup, ArticleReference, PageSize,
        repository::find_article_head,
        service::{fetch_limit, truncate_to_page},
    },
    error::ApiError,
    pagination::TimestampCursor,
};

const MAX_WATCHED_ARTICLES: i64 = 1_000;

#[derive(Debug, thiserror::Error)]
pub(super) enum WatchArticleError {
    #[error("the article does not exist")]
    NotFound,
    #[error("an account can watch at most 1000 articles")]
    WatchlistFull,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<WatchArticleError> for ApiError {
    fn from(error: WatchArticleError) -> Self {
        match error {
            WatchArticleError::NotFound => Self::NotFound,
            WatchArticleError::WatchlistFull => Self::conflict("watchlist_full", error),
            WatchArticleError::Database(error) => Self::internal(error),
        }
    }
}

#[derive(Serialize)]
pub(super) struct WatchedArticle {
    article: ArticleReference,
    watched_at: String,
    last_changed_at: String,
}

#[derive(Serialize)]
pub(super) struct Watchlist {
    articles: Vec<WatchedArticle>,
    next_cursor: Option<String>,
}

pub(super) async fn list_watched_articles(
    db: &PgPool,
    account: IdentityId,
    before: Option<TimestampCursor>,
    page_size: PageSize,
) -> Result<Watchlist, sqlx::Error> {
    let mut rows =
        repository::list_watched_articles(db, account, before, fetch_limit(page_size)).await?;
    let next_cursor = truncate_to_page(&mut rows, page_size).map(|row| {
        TimestampCursor {
            micros: row.watched_at_micros,
            id: row.article.id.as_uuid(),
        }
        .to_string()
    });
    let articles = rows
        .into_iter()
        .map(|row| WatchedArticle {
            article: ArticleReference::from(row.article),
            watched_at: row.watched_at,
            last_changed_at: row.last_changed_at,
        })
        .collect();
    Ok(Watchlist {
        articles,
        next_cursor,
    })
}

async fn find_article(
    connection: &mut PgConnection,
    article: &ArticleLookup,
) -> Result<ArticleId, WatchArticleError> {
    find_article_head(connection, article)
        .await?
        .map(|article| article.id)
        .ok_or(WatchArticleError::NotFound)
}

pub(super) async fn is_article_watched(
    db: &PgPool,
    account: IdentityId,
    article: &ArticleLookup,
) -> Result<bool, WatchArticleError> {
    let mut connection = db.acquire().await?;
    let article = find_article(&mut connection, article).await?;
    Ok(repository::is_watched(&mut *connection, account, article).await?)
}

pub(super) async fn watch_article(
    db: &PgPool,
    account: IdentityId,
    article: &ArticleLookup,
) -> Result<(), WatchArticleError> {
    let mut transaction = db.begin().await?;
    let article = find_article(&mut transaction, article).await?;
    repository::lock_watchlist(&mut transaction, account).await?;
    if repository::is_watched(&mut *transaction, account, article).await? {
        return Ok(());
    }
    if repository::count_watched_articles(&mut transaction, account).await? >= MAX_WATCHED_ARTICLES
    {
        return Err(WatchArticleError::WatchlistFull);
    }
    repository::insert_watch(&mut transaction, account, article).await?;
    transaction.commit().await?;
    Ok(())
}

pub(super) async fn unwatch_article(
    db: &PgPool,
    account: IdentityId,
    article: &ArticleLookup,
) -> Result<(), WatchArticleError> {
    let mut connection = db.acquire().await?;
    let article = find_article(&mut connection, article).await?;
    repository::delete_watch(&mut *connection, account, article).await?;
    Ok(())
}
