// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::repository::{self, LanguageChangeRow, NewLanguageChange};
use crate::{
    accounts::{IdentityId, IdentityKind},
    articles::{
        ArticleId, ArticleLookup, FindArticleError, PageSize,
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
    pub actor_kind: IdentityKind,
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
            actor_kind: row.actor_kind,
            created_at: row.created_at,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleLanguageChangePage {
    pub article_id: ArticleId,
    pub language: ContentLanguage,
    pub slug: String,
    pub changes: Vec<ArticleLanguageChange>,
    pub next_cursor: Option<ArticleLanguageChangeId>,
}

pub(in crate::articles) async fn record_language_change(
    connection: &mut PgConnection,
    article: ArticleId,
    previous_language: &str,
    language: ContentLanguage,
    actor: IdentityId,
) -> Result<(), sqlx::Error> {
    repository::insert_language_change(
        connection,
        &NewLanguageChange {
            id: ArticleLanguageChangeId::generate(),
            article,
            previous_language,
            language,
            actor,
        },
    )
    .await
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
        article_id: article.id,
        language: ContentLanguage::from_stored(&article.language),
        slug: article.slug,
        changes,
        next_cursor,
    })
}
