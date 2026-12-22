// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use super::{
    ChangeKind, ChangeKindFilter,
    repository::{
        self, AddressDetailsRow, ArticleReferenceRow, ChangeRow, ChangedRevisionRow,
        TextKindDetailsRow,
    },
};
use crate::{
    accounts::{IdentityId, IdentityKind, Username, find_active_identity_by_username},
    articles::{
        ArticleId, ArticleReference, PageSize, RevisionId, TextKind,
        service::{fetch_limit, truncate_to_page},
    },
    content_language::{ContentLanguage, ContentLanguageFilter},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct ChangeId(Uuid);

impl ChangeId {
    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl From<Uuid> for ChangeId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BotFilter {
    #[default]
    Include,
    Exclude,
}

impl BotFilter {
    pub fn parse(value: &str) -> Result<Self, &'static str> {
        match value {
            "include" => Ok(Self::Include),
            "exclude" => Ok(Self::Exclude),
            _ => Err("bots must be include or exclude"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChangeFilter {
    pub kinds: ChangeKindFilter,
    pub language: Option<ContentLanguageFilter>,
    pub bots: BotFilter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct RevisionReference {
    pub article_id: ArticleId,
    pub revision_id: RevisionId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChangedRevision {
    pub id: RevisionId,
    pub parent_id: Option<RevisionId>,
    pub summary: String,
    pub summary_redacted: bool,
    pub redacted_at: Option<String>,
    pub restored_from_revision_id: Option<RevisionId>,
    pub reverted_revision_id: Option<RevisionId>,
    pub translation_source: Option<RevisionReference>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum ChangeDetails {
    Address {
        previous_language: ContentLanguage,
        language: ContentLanguage,
        previous_slug: Option<String>,
        previous_slug_redacted: bool,
        slug: Option<String>,
        slug_redacted: bool,
        reason: Option<String>,
        reason_redacted: bool,
    },
    TextKind {
        previous_text_kind: TextKind,
        text_kind: TextKind,
    },
    Translation {
        linked_article: Option<ArticleReference>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub id: ChangeId,
    pub kind: ChangeKind,
    pub created_at: String,
    pub article: ArticleReference,
    pub actor_id: Option<IdentityId>,
    pub actor_username: Option<String>,
    pub actor_kind: Option<IdentityKind>,
    pub revision: Option<ChangedRevision>,
    pub details: Option<ChangeDetails>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangePage {
    pub changes: Vec<Change>,
    pub next_cursor: Option<ChangeId>,
}

impl TryFrom<ChangeRow> for Change {
    type Error = sqlx::Error;

    fn try_from(row: ChangeRow) -> Result<Self, Self::Error> {
        let kind =
            ChangeKind::parse(&row.kind).map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
        let details = match kind {
            ChangeKind::Created
            | ChangeKind::Edited
            | ChangeKind::Restored
            | ChangeKind::Reverted
            | ChangeKind::Translated => None,
            ChangeKind::LanguageChanged | ChangeKind::AddressChanged => {
                row.address.map(|Json(address)| address.into())
            }
            ChangeKind::TextKindChanged => row.text_kind.map(|Json(text_kind)| text_kind.into()),
            ChangeKind::TranslationLinked | ChangeKind::TranslationUnlinked => {
                Some(ChangeDetails::Translation {
                    linked_article: row.linked_article.map(|Json(article)| article.into()),
                })
            }
        };
        let actor_kind = row
            .actor_kind
            .map(IdentityKind::try_from)
            .transpose()
            .map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
        Ok(Self {
            id: row.id,
            kind,
            created_at: row.created_at,
            article: row.article.0.into(),
            actor_id: row.actor_id,
            actor_username: row.actor_username,
            actor_kind,
            revision: row.revision.map(|Json(revision)| revision.into()),
            details,
        })
    }
}

impl From<ArticleReferenceRow> for ArticleReference {
    fn from(row: ArticleReferenceRow) -> Self {
        Self {
            id: ArticleId::from(row.id),
            language: ContentLanguage::from_stored(&row.language),
            slug: row.slug,
            title: row.title,
            title_redacted: row.title_redacted,
            text_kind: TextKind::from_stored(&row.text_kind),
        }
    }
}

impl From<ChangedRevisionRow> for ChangedRevision {
    fn from(row: ChangedRevisionRow) -> Self {
        Self {
            id: RevisionId::from(row.id),
            parent_id: row.parent_id.map(RevisionId::from),
            summary: row.summary,
            summary_redacted: row.summary_redacted,
            redacted_at: row.redacted_at,
            restored_from_revision_id: row.restored_from_revision_id.map(RevisionId::from),
            reverted_revision_id: row.reverted_revision_id.map(RevisionId::from),
            translation_source: row.translation_source.map(|source| RevisionReference {
                article_id: ArticleId::from(source.article_id),
                revision_id: RevisionId::from(source.revision_id),
            }),
        }
    }
}

impl From<AddressDetailsRow> for ChangeDetails {
    fn from(row: AddressDetailsRow) -> Self {
        Self::Address {
            previous_language: ContentLanguage::from_stored(&row.previous_language),
            language: ContentLanguage::from_stored(&row.language),
            previous_slug: row.previous_slug,
            previous_slug_redacted: row.previous_slug_redacted,
            slug: row.slug,
            slug_redacted: row.slug_redacted,
            reason: row.reason,
            reason_redacted: row.reason_redacted,
        }
    }
}

impl From<TextKindDetailsRow> for ChangeDetails {
    fn from(row: TextKindDetailsRow) -> Self {
        Self::TextKind {
            previous_text_kind: TextKind::from_stored(&row.previous_text_kind),
            text_kind: TextKind::from_stored(&row.text_kind),
        }
    }
}

fn into_page(rows: Vec<ChangeRow>, page_size: PageSize) -> Result<ChangePage, sqlx::Error> {
    let mut changes = rows
        .into_iter()
        .map(Change::try_from)
        .collect::<Result<Vec<_>, _>>()?;
    let next_cursor = truncate_to_page(&mut changes, page_size).map(|change| change.id);
    Ok(ChangePage {
        changes,
        next_cursor,
    })
}

pub async fn list_changes(
    db: &PgPool,
    filter: &ChangeFilter,
    before: Option<ChangeId>,
    page_size: PageSize,
) -> Result<ChangePage, sqlx::Error> {
    let mut connection = db.acquire().await?;
    let limit = fetch_limit(page_size);
    let rows = repository::list_changes(&mut connection, None, filter, before, limit).await?;
    into_page(rows, page_size)
}

pub async fn list_contributions(
    db: &PgPool,
    username: &Username,
    filter: &ChangeFilter,
    before: Option<ChangeId>,
    page_size: PageSize,
) -> Result<Option<ChangePage>, sqlx::Error> {
    let mut connection = db.acquire().await?;
    let account = find_active_identity_by_username(&mut *connection, username).await?;
    if account.is_none() {
        return Ok(None);
    }
    let limit = fetch_limit(page_size);
    let rows = repository::list_changes(&mut connection, account, filter, before, limit).await?;
    into_page(rows, page_size).map(Some)
}
