// SPDX-License-Identifier: AGPL-3.0-only

use escarp_core::document::{
    CURRENT_SCHEMA_VERSION, Document, DocumentError, DocumentKind, ErrorCode, ValidatedDocument,
    ValidationLevel,
};
use serde_json::Value;
use sqlx::{PgConnection, PgExecutor, PgPool};

use super::{
    Draft, DraftChanges, DraftId, DraftLimits, DraftMetadata, DraftPublication, DraftTarget,
    DraftUsage, DraftVersion, SavedDraft,
    repository::{self, LockedDraft, NewDraft, StoredDraftDocument},
};
use crate::{
    accounts::IdentityId,
    articles::{
        ArticleId, ArticleLookup, ArticleSlug, ArticleSlugError, CreateArticleError,
        PublishRevisionError, PublishingLimits, RevisionId, RevisionSummary,
        create_article_in_transaction, publish_revision_in_transaction, referenced_media,
    },
    media::{MediaId, MediaReferenceError, replace_draft_media},
};

const MAX_TITLE_CHARACTERS: usize = 300;

#[derive(Debug, thiserror::Error)]
pub enum CreateDraftError {
    #[error(transparent)]
    InvalidDocument(DocumentError),
    #[error("a draft of this article already exists")]
    DraftExists(DraftId),
    #[error("the base revision does not belong to the article")]
    UnknownBaseRevision,
    #[error("the draft quota of the account is exhausted")]
    QuotaExceeded(DraftUsage),
    #[error("the document references media that does not exist or is not available")]
    UnavailableMedia(MediaId),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum SaveDraftError {
    #[error("the draft does not exist")]
    NotFound,
    #[error("the draft has already been published")]
    Published {
        article_id: ArticleId,
        revision_id: RevisionId,
    },
    #[error("the draft has changed since this version")]
    Conflict { current: DraftVersion },
    #[error(transparent)]
    InvalidDocument(DocumentError),
    #[error("the base revision does not belong to the article")]
    UnknownBaseRevision,
    #[error("only drafts of existing articles have a base revision")]
    BaseRevisionNotApplicable,
    #[error("only drafts of new articles have a slug")]
    SlugNotApplicable,
    #[error("the draft quota of the account is exhausted")]
    QuotaExceeded(DraftUsage),
    #[error("the document references media that does not exist or is not available")]
    UnavailableMedia(MediaId),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum DeleteDraftError {
    #[error("the draft does not exist")]
    NotFound,
    #[error("the draft has already been published")]
    Published {
        article_id: ArticleId,
        revision_id: RevisionId,
    },
    #[error("the draft has changed since this version")]
    Conflict { current: DraftVersion },
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum FindDraftError {
    #[error("the draft does not exist")]
    NotFound,
    #[error("the draft has already been published")]
    Published {
        article_id: ArticleId,
        revision_id: RevisionId,
    },
    #[error("stored draft {} is not a valid document: {}", .draft.as_uuid(), .code.as_str())]
    StoredDocument { draft: DraftId, code: ErrorCode },
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum PublishDraftError {
    #[error("the draft does not exist")]
    NotFound,
    #[error("the draft has already been published with a different request")]
    AlreadyPublished {
        article_id: ArticleId,
        revision_id: RevisionId,
    },
    #[error("the draft has changed since this version")]
    Conflict { current: DraftVersion },
    #[error("stored draft {} is not a valid document: {}", .draft.as_uuid(), .code.as_str())]
    StoredDocument { draft: DraftId, code: ErrorCode },
    #[error(transparent)]
    InvalidDocument(DocumentError),
    #[error("a slug is required to publish a new article")]
    SlugRequired,
    #[error(transparent)]
    InvalidSlug(ArticleSlugError),
    #[error(transparent)]
    Create(CreateArticleError),
    #[error(transparent)]
    Publish(PublishRevisionError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

enum MissingDraft {
    NotFound,
    Published {
        article_id: ArticleId,
        revision_id: RevisionId,
    },
}

impl From<MediaReferenceError> for CreateDraftError {
    fn from(error: MediaReferenceError) -> Self {
        match error {
            MediaReferenceError::Database(error) => Self::Database(error),
            MediaReferenceError::Unavailable(id)
            | MediaReferenceError::NotReady(id)
            | MediaReferenceError::NotReleased(id) => Self::UnavailableMedia(id),
        }
    }
}

impl From<MediaReferenceError> for SaveDraftError {
    fn from(error: MediaReferenceError) -> Self {
        match error {
            MediaReferenceError::Database(error) => Self::Database(error),
            MediaReferenceError::Unavailable(id)
            | MediaReferenceError::NotReady(id)
            | MediaReferenceError::NotReleased(id) => Self::UnavailableMedia(id),
        }
    }
}

impl From<MissingDraft> for SaveDraftError {
    fn from(missing: MissingDraft) -> Self {
        match missing {
            MissingDraft::NotFound => Self::NotFound,
            MissingDraft::Published {
                article_id,
                revision_id,
            } => Self::Published {
                article_id,
                revision_id,
            },
        }
    }
}

impl From<MissingDraft> for DeleteDraftError {
    fn from(missing: MissingDraft) -> Self {
        match missing {
            MissingDraft::NotFound => Self::NotFound,
            MissingDraft::Published {
                article_id,
                revision_id,
            } => Self::Published {
                article_id,
                revision_id,
            },
        }
    }
}

impl From<MissingDraft> for FindDraftError {
    fn from(missing: MissingDraft) -> Self {
        match missing {
            MissingDraft::NotFound => Self::NotFound,
            MissingDraft::Published {
                article_id,
                revision_id,
            } => Self::Published {
                article_id,
                revision_id,
            },
        }
    }
}

pub async fn create_draft(
    db: &PgPool,
    owner: IdentityId,
    target: DraftTarget,
    document: Value,
    limits: &DraftLimits,
) -> Result<SavedDraft, CreateDraftError> {
    let validated =
        Document::from_value_with(document, DocumentKind::Article, ValidationLevel::Draft)
            .map_err(CreateDraftError::InvalidDocument)?;
    let stored = store_document(&validated.document)?;
    let id = DraftId::generate();

    let mut transaction = db.begin().await?;
    repository::lock_owner_drafts(&mut transaction, owner).await?;
    let usage = repository::find_usage(&mut transaction, owner, None).await?;
    if let Some(exceeded) = exceeded_usage(&usage, 1, stored.bytes, limits) {
        return Err(CreateDraftError::QuotaExceeded(exceeded));
    }
    if let DraftTarget::Article {
        article_id,
        base_revision_id,
    } = &target
    {
        if let Some(existing) =
            repository::find_article_draft(&mut transaction, owner, *article_id).await?
        {
            return Err(CreateDraftError::DraftExists(existing));
        }
        if !repository::revision_belongs_to_article(
            &mut transaction,
            *article_id,
            *base_revision_id,
        )
        .await?
        {
            return Err(CreateDraftError::UnknownBaseRevision);
        }
    }
    repository::insert_draft(
        &mut transaction,
        &NewDraft {
            id,
            owner,
            kind: target.kind(),
            stored: &stored,
        },
    )
    .await?;
    repository::insert_article_binding(&mut transaction, id, owner, &target).await?;
    replace_draft_media(
        &mut transaction,
        id.as_uuid(),
        owner,
        &referenced_media(&validated.document),
    )
    .await?;
    let metadata = read_metadata(&mut transaction, owner, id).await?;
    transaction.commit().await?;

    Ok(saved(metadata, validated))
}

pub async fn save_draft(
    db: &PgPool,
    owner: IdentityId,
    draft: DraftId,
    expected: DraftVersion,
    document: Value,
    changes: DraftChanges,
    limits: &DraftLimits,
) -> Result<SavedDraft, SaveDraftError> {
    let validated =
        Document::from_value_with(document, DocumentKind::Article, ValidationLevel::Draft)
            .map_err(SaveDraftError::InvalidDocument)?;
    let stored = store_document(&validated.document)?;

    let mut transaction = db.begin().await?;
    repository::lock_owner_drafts(&mut transaction, owner).await?;
    let Some(locked) = repository::lock_draft(&mut transaction, owner, draft).await? else {
        return Err(find_missing_draft(&mut transaction, owner, draft)
            .await?
            .into());
    };
    if locked.version != expected {
        return Err(SaveDraftError::Conflict {
            current: locked.version,
        });
    }
    check_changes(&mut transaction, &locked, &changes).await?;
    if stored.bytes > locked.document_bytes {
        let usage = repository::find_usage(&mut transaction, owner, Some(draft)).await?;
        if let Some(exceeded) = exceeded_usage(&usage, 0, stored.bytes, limits) {
            return Err(SaveDraftError::QuotaExceeded(exceeded));
        }
    }
    repository::update_document(&mut transaction, draft, &stored).await?;
    if let Some(base) = changes.base_revision_id {
        repository::update_base_revision(&mut transaction, draft, base).await?;
    }
    if let Some(slug) = &changes.slug {
        repository::update_proposed_slug(&mut transaction, draft, slug).await?;
    }
    replace_draft_media(
        &mut transaction,
        draft.as_uuid(),
        owner,
        &referenced_media(&validated.document),
    )
    .await?;
    let metadata = read_metadata(&mut transaction, owner, draft).await?;
    transaction.commit().await?;

    Ok(saved(metadata, validated))
}

pub async fn delete_draft(
    db: &PgPool,
    owner: IdentityId,
    draft: DraftId,
    expected: DraftVersion,
) -> Result<(), DeleteDraftError> {
    let mut transaction = db.begin().await?;
    let Some(locked) = repository::lock_draft(&mut transaction, owner, draft).await? else {
        return Err(find_missing_draft(&mut transaction, owner, draft)
            .await?
            .into());
    };
    if locked.version != expected {
        return Err(DeleteDraftError::Conflict {
            current: locked.version,
        });
    }
    repository::delete_draft(&mut transaction, draft).await?;
    transaction.commit().await?;
    Ok(())
}

pub async fn find_draft(
    db: &PgPool,
    owner: IdentityId,
    draft: DraftId,
) -> Result<Draft, FindDraftError> {
    let Some(row) = repository::find_draft(db, owner, draft).await? else {
        let mut connection = db.acquire().await?;
        return Err(find_missing_draft(&mut connection, owner, draft)
            .await?
            .into());
    };
    let (metadata, document) = row.into_parts();
    let validated =
        Document::from_value_with(document, DocumentKind::Article, ValidationLevel::Draft)
            .map_err(|error| FindDraftError::StoredDocument {
                draft,
                code: error.code(),
            })?;
    Ok(Draft {
        metadata,
        document: validated.document,
        diagnostics: validated.diagnostics,
        diagnostics_truncated: validated.diagnostics_truncated,
    })
}

pub async fn list_drafts(
    db: &PgPool,
    owner: IdentityId,
    article: Option<ArticleId>,
) -> Result<Vec<DraftMetadata>, sqlx::Error> {
    repository::list_drafts(db, owner, article).await
}

pub async fn publish_draft(
    db: &PgPool,
    owner: IdentityId,
    draft: DraftId,
    expected: DraftVersion,
    summary: &RevisionSummary,
    limits: &PublishingLimits,
) -> Result<DraftPublication, PublishDraftError> {
    let mut transaction = db.begin().await?;
    let Some(locked) = repository::lock_draft(&mut transaction, owner, draft).await? else {
        return find_publication_replay(&mut *transaction, owner, draft, expected, summary)
            .await?
            .ok_or(PublishDraftError::NotFound);
    };
    if locked.version != expected {
        return Err(PublishDraftError::Conflict {
            current: locked.version,
        });
    }
    let stored = repository::load_document(&mut transaction, draft).await?;
    let document = match Document::from_value(stored) {
        Ok(document) => document,
        Err(error) => return Err(classify_unpublishable(&mut transaction, draft, error).await),
    };
    let published = match (locked.article_id, locked.base_revision_id) {
        (Some(article_id), Some(base)) => publish_revision_in_transaction(
            &mut transaction,
            &ArticleLookup::Id(article_id),
            base,
            owner,
            &document,
            summary,
            limits,
        )
        .await
        .map_err(PublishDraftError::Publish)?,
        _ => {
            let slug = locked
                .proposed_slug
                .as_deref()
                .ok_or(PublishDraftError::SlugRequired)?;
            let slug =
                ArticleSlug::parse_for_new_article(slug).map_err(PublishDraftError::InvalidSlug)?;
            create_article_in_transaction(
                &mut transaction,
                owner,
                &slug,
                &document,
                summary,
                limits,
            )
            .await
            .map_err(PublishDraftError::Create)?
        }
    };
    repository::insert_publication(
        &mut transaction,
        draft,
        owner,
        expected,
        published.article_id,
        published.revision_id,
    )
    .await?;
    repository::delete_draft(&mut transaction, draft).await?;
    transaction.commit().await?;

    Ok(DraftPublication {
        article_id: published.article_id,
        revision_id: published.revision_id,
        replayed: false,
    })
}

pub async fn find_publication_replay(
    executor: impl PgExecutor<'_>,
    owner: IdentityId,
    draft: DraftId,
    expected: DraftVersion,
    summary: &RevisionSummary,
) -> Result<Option<DraftPublication>, PublishDraftError> {
    let Some(publication) = repository::find_publication(executor, owner, draft).await? else {
        return Ok(None);
    };
    if publication.draft_version != expected || publication.summary != summary.as_str() {
        return Err(PublishDraftError::AlreadyPublished {
            article_id: publication.article_id,
            revision_id: publication.revision_id,
        });
    }
    Ok(Some(DraftPublication {
        article_id: publication.article_id,
        revision_id: publication.revision_id,
        replayed: true,
    }))
}

async fn classify_unpublishable(
    connection: &mut PgConnection,
    draft: DraftId,
    error: DocumentError,
) -> PublishDraftError {
    let stored = match repository::load_document(connection, draft).await {
        Ok(stored) => stored,
        Err(error) => return PublishDraftError::Database(error),
    };
    match Document::from_value_with(stored, DocumentKind::Article, ValidationLevel::Draft) {
        Ok(_) => PublishDraftError::InvalidDocument(error),
        Err(unreadable) => PublishDraftError::StoredDocument {
            draft,
            code: unreadable.code(),
        },
    }
}

async fn find_missing_draft(
    connection: &mut PgConnection,
    owner: IdentityId,
    draft: DraftId,
) -> Result<MissingDraft, sqlx::Error> {
    Ok(
        match repository::find_publication(connection, owner, draft).await? {
            Some(publication) => MissingDraft::Published {
                article_id: publication.article_id,
                revision_id: publication.revision_id,
            },
            None => MissingDraft::NotFound,
        },
    )
}

async fn check_changes(
    connection: &mut PgConnection,
    locked: &LockedDraft,
    changes: &DraftChanges,
) -> Result<(), SaveDraftError> {
    if let Some(base) = changes.base_revision_id {
        let Some(article) = locked.article_id else {
            return Err(SaveDraftError::BaseRevisionNotApplicable);
        };
        if !repository::revision_belongs_to_article(connection, article, base).await? {
            return Err(SaveDraftError::UnknownBaseRevision);
        }
    }
    if changes.slug.is_some() && locked.article_id.is_some() {
        return Err(SaveDraftError::SlugNotApplicable);
    }
    Ok(())
}

async fn read_metadata(
    connection: &mut PgConnection,
    owner: IdentityId,
    draft: DraftId,
) -> Result<DraftMetadata, sqlx::Error> {
    repository::find_metadata(connection, owner, draft)
        .await?
        .ok_or(sqlx::Error::RowNotFound)
}

fn store_document(document: &Document) -> Result<StoredDraftDocument, sqlx::Error> {
    let encoded =
        serde_json::to_string(document).map_err(|error| sqlx::Error::Encode(Box::new(error)))?;
    let bytes =
        i32::try_from(encoded.len()).map_err(|error| sqlx::Error::Encode(Box::new(error)))?;
    let schema_version = i32::try_from(CURRENT_SCHEMA_VERSION)
        .map_err(|error| sqlx::Error::Encode(Box::new(error)))?;
    Ok(StoredDraftDocument {
        schema_version,
        encoded,
        bytes,
        title: document
            .title_text()
            .chars()
            .take(MAX_TITLE_CHARACTERS)
            .collect(),
    })
}

fn exceeded_usage(
    usage: &repository::DraftUsageRow,
    added_drafts: u64,
    document_bytes: i32,
    limits: &DraftLimits,
) -> Option<DraftUsage> {
    let drafts = u64::try_from(usage.drafts).unwrap_or(0);
    let stored_bytes = u64::try_from(usage.stored_bytes).unwrap_or(0);
    let new_bytes = u64::try_from(document_bytes).unwrap_or(0);
    let too_many = drafts + added_drafts > u64::from(limits.draft_limit);
    let too_large = stored_bytes.saturating_add(new_bytes) > limits.quota_bytes;
    (too_many || too_large).then_some(DraftUsage {
        drafts,
        stored_bytes,
        draft_limit: limits.draft_limit,
        quota_bytes: limits.quota_bytes,
    })
}

fn saved(metadata: DraftMetadata, validated: ValidatedDocument) -> SavedDraft {
    SavedDraft {
        metadata,
        diagnostics: validated.diagnostics,
        diagnostics_truncated: validated.diagnostics_truncated,
    }
}
