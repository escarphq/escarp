// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use super::repository::{self, LanguageAddressChangeRow};
use crate::{
    accounts::IdentityId,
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
pub struct LanguageAddressChangeId(Uuid);

impl LanguageAddressChangeId {
    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl From<Uuid> for LanguageAddressChangeId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlugTransition {
    pub previous: String,
    pub current: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageAddressChange {
    pub id: LanguageAddressChangeId,
    pub previous_language: ContentLanguage,
    pub language: ContentLanguage,
    pub slugs: Option<SlugTransition>,
    pub reason: Option<String>,
    pub actor_id: IdentityId,
    pub actor_username: String,
    pub created_at: String,
}

impl From<LanguageAddressChangeRow> for LanguageAddressChange {
    fn from(row: LanguageAddressChangeRow) -> Self {
        Self {
            id: row.id,
            previous_language: ContentLanguage::from_stored(&row.previous_language),
            language: ContentLanguage::from_stored(&row.language),
            slugs: row
                .previous_slug
                .zip(row.slug)
                .map(|(previous, current)| SlugTransition { previous, current }),
            reason: row.reason,
            actor_id: row.actor_id,
            actor_username: row.actor_username,
            created_at: row.created_at,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageAddressChangePage {
    pub article_id: ArticleId,
    pub language: ContentLanguage,
    pub slug: String,
    pub changes: Vec<LanguageAddressChange>,
    pub next_cursor: Option<LanguageAddressChangeId>,
}

pub async fn list_language_address_changes(
    db: &PgPool,
    article: &ArticleLookup,
    before: Option<LanguageAddressChangeId>,
    page_size: PageSize,
) -> Result<LanguageAddressChangePage, FindArticleError> {
    let mut snapshot = db
        .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .await?;
    let article = find_article_head(&mut snapshot, article)
        .await?
        .ok_or(FindArticleError::NotFound)?;
    let rows = repository::list_language_address_changes(
        &mut snapshot,
        article.id,
        before,
        fetch_limit(page_size),
    )
    .await?;
    snapshot.commit().await?;

    let mut changes: Vec<LanguageAddressChange> =
        rows.into_iter().map(LanguageAddressChange::from).collect();
    let next_cursor = truncate_to_page(&mut changes, page_size).map(|change| change.id);
    Ok(LanguageAddressChangePage {
        article_id: article.id,
        language: ContentLanguage::from_stored(&article.language),
        slug: article.slug,
        changes,
        next_cursor,
    })
}
