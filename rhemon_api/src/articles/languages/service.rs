// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use super::repository::{self, LanguageChangeRow, NewLanguageChange};
use crate::{
    accounts::IdentityId,
    articles::{
        ArticleLookup, FindArticleError, PageSize,
        repository::find_article_head,
        service::{fetch_limit, truncate_to_page},
    },
    content_language::ContentLanguage,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct ArticleLanguageChangeId(Uuid);

impl ArticleLanguageChangeId {
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl From<Uuid> for ArticleLanguageChangeId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleLanguageChange {
    pub id: ArticleLanguageChangeId,
    pub previous_language: ContentLanguage,
    pub language: ContentLanguage,
    pub actor_id: IdentityId,
    pub actor_username: String,
    pub created_at: String,
}

impl From<LanguageChangeRow> for ArticleLanguageChange {
    fn from(row: LanguageChangeRow) -> Self {
        Self {
            id: row.id,
            previous_language: ContentLanguage::from_stored(&row.previous_language),
            language: ContentLanguage::from_stored(&row.language),
            actor_id: row.actor_id,
            actor_username: row.actor_username,
            created_at: row.created_at,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleLanguageChangePage {
    pub changes: Vec<ArticleLanguageChange>,
    pub next_cursor: Option<ArticleLanguageChangeId>,
}

#[derive(Debug, thiserror::Error)]
pub enum ChangeArticleLanguageError {
    #[error("the article does not exist")]
    NotFound,
    #[error("the language of an article cannot be changed to und")]
    Undetermined,
    #[error("the language of the article has changed")]
    Conflict { current: ContentLanguage },
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub async fn change_article_language(
    db: &PgPool,
    article: &ArticleLookup,
    expected: ContentLanguage,
    language: ContentLanguage,
    actor: IdentityId,
) -> Result<(), ChangeArticleLanguageError> {
    if language == ContentLanguage::UNDETERMINED {
        return Err(ChangeArticleLanguageError::Undetermined);
    }
    let mut transaction = db.begin().await?;
    let article = repository::lock_article_language(&mut transaction, article)
        .await?
        .ok_or(ChangeArticleLanguageError::NotFound)?;
    let current = ContentLanguage::from_stored(&article.language);
    if current == language {
        return Ok(());
    }
    if current != expected {
        return Err(ChangeArticleLanguageError::Conflict { current });
    }
    repository::update_article_language(&mut transaction, article.id, language).await?;
    repository::insert_language_change(
        &mut transaction,
        &NewLanguageChange {
            id: ArticleLanguageChangeId::generate(),
            article: &article,
            language,
            actor,
        },
    )
    .await?;
    transaction.commit().await?;
    Ok(())
}

pub async fn list_article_language_changes(
    db: &PgPool,
    article: &ArticleLookup,
    before: Option<ArticleLanguageChangeId>,
    page_size: PageSize,
) -> Result<ArticleLanguageChangePage, FindArticleError> {
    let mut connection = db.acquire().await?;
    let article = find_article_head(&mut connection, article)
        .await?
        .ok_or(FindArticleError::NotFound)?;
    let rows = repository::list_language_changes(
        &mut connection,
        article.id,
        before,
        fetch_limit(page_size),
    )
    .await?;
    let mut changes: Vec<ArticleLanguageChange> =
        rows.into_iter().map(ArticleLanguageChange::from).collect();
    let next_cursor = truncate_to_page(&mut changes, page_size).map(|change| change.id);
    Ok(ArticleLanguageChangePage {
        changes,
        next_cursor,
    })
}
