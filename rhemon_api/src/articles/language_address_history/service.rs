// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use super::repository::{
    self, AddressEventRow, LanguageAddressChangeRow, TextKindEventRow, TranslatedArticleRow,
    TranslationEventRow,
};
use crate::{
    accounts::{IdentityId, IdentityKind},
    articles::{
        ArticleId, ArticleLookup, FindArticleError, PageSize, RevisionId, TextKind,
        TranslatedArticle, TranslationAction,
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
pub enum LanguageAddressEvent {
    Address {
        previous_language: ContentLanguage,
        previous_address_id: Option<Uuid>,
        language: ContentLanguage,
        address_id: Option<Uuid>,
        previous_slug: Option<String>,
        slug: Option<String>,
        reason: Option<String>,
        reason_redacted: bool,
    },
    Translation {
        action: TranslationAction,
        article: TranslatedArticle,
        linked_article: Option<TranslatedArticle>,
    },
    TextKind {
        previous_text_kind: TextKind,
        text_kind: TextKind,
        after_revision_id: RevisionId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageAddressChange {
    pub id: LanguageAddressChangeId,
    pub event: LanguageAddressEvent,
    pub actor_id: Option<IdentityId>,
    pub actor_username: Option<String>,
    pub actor_kind: Option<IdentityKind>,
    pub created_at: String,
}

impl TryFrom<LanguageAddressChangeRow> for LanguageAddressChange {
    type Error = sqlx::Error;

    fn try_from(row: LanguageAddressChangeRow) -> Result<Self, Self::Error> {
        let event = match (row.address, row.translation, row.text_kind) {
            (Some(Json(address)), _, _) => LanguageAddressEvent::from(address),
            (None, Some(Json(translation)), _) => LanguageAddressEvent::try_from(translation)?,
            (None, None, Some(Json(text_kind))) => LanguageAddressEvent::from(text_kind),
            (None, None, None) => return Err(sqlx::Error::RowNotFound),
        };
        let actor_kind = row
            .actor_kind
            .map(IdentityKind::try_from)
            .transpose()
            .map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
        Ok(Self {
            id: row.id,
            event,
            actor_id: row.actor_id,
            actor_username: row.actor_username,
            actor_kind,
            created_at: row.created_at,
        })
    }
}

impl From<AddressEventRow> for LanguageAddressEvent {
    fn from(row: AddressEventRow) -> Self {
        Self::Address {
            previous_language: ContentLanguage::from_stored(&row.previous_language),
            language: ContentLanguage::from_stored(&row.language),
            previous_address_id: row.previous_address_id,
            address_id: row.address_id,
            previous_slug: row.previous_slug,
            slug: row.slug,
            reason: row.reason,
            reason_redacted: row.reason_redacted,
        }
    }
}

impl From<TextKindEventRow> for LanguageAddressEvent {
    fn from(row: TextKindEventRow) -> Self {
        Self::TextKind {
            previous_text_kind: TextKind::from_stored(&row.previous_text_kind),
            text_kind: TextKind::from_stored(&row.text_kind),
            after_revision_id: RevisionId::from(row.after_revision_id),
        }
    }
}

impl TryFrom<TranslationEventRow> for LanguageAddressEvent {
    type Error = sqlx::Error;

    fn try_from(row: TranslationEventRow) -> Result<Self, Self::Error> {
        let action = TranslationAction::parse(&row.action)
            .ok_or_else(|| sqlx::Error::Decode("unknown translation action".into()))?;
        Ok(Self::Translation {
            action,
            article: TranslatedArticle::from(row.article),
            linked_article: row.linked_article.map(TranslatedArticle::from),
        })
    }
}

impl From<TranslatedArticleRow> for TranslatedArticle {
    fn from(row: TranslatedArticleRow) -> Self {
        Self {
            article_id: row.article_id(),
            language: ContentLanguage::from_stored(&row.language),
            slug: row.slug,
            title: row.title,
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

    let mut changes = rows
        .into_iter()
        .map(LanguageAddressChange::try_from)
        .collect::<Result<Vec<_>, _>>()?;
    let next_cursor = truncate_to_page(&mut changes, page_size).map(|change| change.id);
    Ok(LanguageAddressChangePage {
        article_id: article.id,
        language: ContentLanguage::from_stored(&article.language),
        slug: article.slug,
        changes,
        next_cursor,
    })
}
