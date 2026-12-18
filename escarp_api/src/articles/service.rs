// SPDX-License-Identifier: AGPL-3.0-only

use escarp_core::document::{Document, DocumentError, ErrorCode, NodeKind};
use serde_json::Value;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    ArticleId, ArticleLookup, ArticleRevision, ArticleSlug, ArticleTitle, ArticleTitleError,
    Publication, PublishedRevision, PublishingAllowanceError, PublishingLimitExceeded,
    PublishingLimits, RevisionId, RevisionMetadata, RevisionPage, RevisionPageSize,
    RevisionSummary,
    limits::reserve_publication,
    repository::{self, InsertArticleError, NewRevision},
};
use crate::{
    accounts::IdentityId,
    media::{MediaId, MediaReferenceError, attach_revision_media},
};

#[derive(Debug, thiserror::Error)]
#[error("stored revision {} is not a valid document: {}", .revision.as_uuid(), .code.as_str())]
pub struct StoredDocumentError {
    revision: RevisionId,
    code: ErrorCode,
}

#[derive(Debug, thiserror::Error)]
pub enum CreateArticleError {
    #[error("slug is already taken")]
    SlugTaken,
    #[error(transparent)]
    InvalidTitle(#[from] ArticleTitleError),
    #[error(transparent)]
    InvalidDocument(DocumentError),
    #[error(transparent)]
    LimitExceeded(PublishingLimitExceeded),
    #[error("the document references media that does not exist or is not available")]
    UnavailableMedia(MediaId),
    #[error("the document references media that is not ready yet")]
    MediaNotReady(MediaId),
    #[error("the document references media that is not released for publication")]
    MediaNotReleased(MediaId),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<MediaReferenceError> for CreateArticleError {
    fn from(error: MediaReferenceError) -> Self {
        match error {
            MediaReferenceError::Unavailable(id) => Self::UnavailableMedia(id),
            MediaReferenceError::NotReady(id) => Self::MediaNotReady(id),
            MediaReferenceError::NotReleased(id) => Self::MediaNotReleased(id),
            MediaReferenceError::Database(error) => Self::Database(error),
        }
    }
}

impl From<PublishingAllowanceError> for CreateArticleError {
    fn from(error: PublishingAllowanceError) -> Self {
        match error {
            PublishingAllowanceError::LimitExceeded(exceeded) => Self::LimitExceeded(exceeded),
            PublishingAllowanceError::Database(error) => Self::Database(error),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PublishRevisionError {
    #[error("the article does not exist")]
    NotFound,
    #[error("the base revision is not the current revision of the article")]
    Conflict { head: RevisionId },
    #[error(transparent)]
    InvalidTitle(#[from] ArticleTitleError),
    #[error(transparent)]
    InvalidDocument(DocumentError),
    #[error(transparent)]
    StoredDocument(#[from] StoredDocumentError),
    #[error(transparent)]
    LimitExceeded(PublishingLimitExceeded),
    #[error("the document references media that does not exist or is not available")]
    UnavailableMedia(MediaId),
    #[error("the document references media that is not ready yet")]
    MediaNotReady(MediaId),
    #[error("the document references media that is not released for publication")]
    MediaNotReleased(MediaId),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<MediaReferenceError> for PublishRevisionError {
    fn from(error: MediaReferenceError) -> Self {
        match error {
            MediaReferenceError::Unavailable(id) => Self::UnavailableMedia(id),
            MediaReferenceError::NotReady(id) => Self::MediaNotReady(id),
            MediaReferenceError::NotReleased(id) => Self::MediaNotReleased(id),
            MediaReferenceError::Database(error) => Self::Database(error),
        }
    }
}

impl From<PublishingAllowanceError> for PublishRevisionError {
    fn from(error: PublishingAllowanceError) -> Self {
        match error {
            PublishingAllowanceError::LimitExceeded(exceeded) => Self::LimitExceeded(exceeded),
            PublishingAllowanceError::Database(error) => Self::Database(error),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum FindArticleError {
    #[error("the article or revision does not exist")]
    NotFound,
    #[error(transparent)]
    StoredDocument(#[from] StoredDocumentError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub async fn create_article(
    db: &PgPool,
    author: IdentityId,
    slug: &ArticleSlug,
    document: &Document,
    summary: &RevisionSummary,
    limits: &PublishingLimits,
) -> Result<PublishedRevision, CreateArticleError> {
    document
        .check_unknown_content(None)
        .map_err(CreateArticleError::InvalidDocument)?;
    let title = ArticleTitle::from_document(document)?;
    let encoded = repository::encode_document(document)?;
    let article_id = ArticleId::generate();
    let revision_id = RevisionId::generate();

    let mut transaction = db.begin().await?;
    reserve_publication(
        &mut transaction,
        author,
        Publication::Article,
        encoded_size(&encoded),
        limits,
    )
    .await?;
    repository::insert_article(&mut transaction, article_id, slug, &title, revision_id)
        .await
        .map_err(|error| match error {
            InsertArticleError::SlugTaken => CreateArticleError::SlugTaken,
            InsertArticleError::Database(error) => CreateArticleError::Database(error),
        })?;
    repository::insert_revision(
        &mut transaction,
        &NewRevision {
            id: revision_id,
            article_id,
            parent_id: None,
            author,
            summary,
            document: &encoded,
        },
    )
    .await?;
    attach_revision_media(
        &mut transaction,
        revision_id.as_uuid(),
        None,
        author,
        &referenced_media(document),
    )
    .await?;
    transaction.commit().await?;

    Ok(PublishedRevision {
        article_id,
        revision_id,
        parent_id: None,
        title,
    })
}

pub async fn publish_revision(
    db: &PgPool,
    article: &ArticleLookup,
    base: RevisionId,
    author: IdentityId,
    document: &Document,
    summary: &RevisionSummary,
    limits: &PublishingLimits,
) -> Result<PublishedRevision, PublishRevisionError> {
    let title = ArticleTitle::from_document(document)?;
    let encoded = repository::encode_document(document)?;
    let revision_id = RevisionId::generate();

    let mut transaction = db.begin().await?;
    reserve_publication(
        &mut transaction,
        author,
        Publication::Revision,
        encoded_size(&encoded),
        limits,
    )
    .await?;
    let (article, head) = repository::lock_article_head(&mut transaction, article)
        .await?
        .ok_or(PublishRevisionError::NotFound)?;
    if head != base {
        return Err(PublishRevisionError::Conflict { head });
    }
    check_unknown_content_against_base(&mut transaction, document, base).await?;
    repository::insert_revision(
        &mut transaction,
        &NewRevision {
            id: revision_id,
            article_id: article,
            parent_id: Some(base),
            author,
            summary,
            document: &encoded,
        },
    )
    .await?;
    attach_revision_media(
        &mut transaction,
        revision_id.as_uuid(),
        Some(base.as_uuid()),
        author,
        &referenced_media(document),
    )
    .await?;
    repository::update_article_head(&mut transaction, article, revision_id, &title).await?;
    transaction.commit().await?;

    Ok(PublishedRevision {
        article_id: article,
        revision_id,
        parent_id: Some(base),
        title,
    })
}

fn referenced_media(document: &Document) -> Vec<Uuid> {
    document
        .nodes()
        .values()
        .filter_map(|node| match node.kind {
            NodeKind::Figure { media, .. } => Some(media.as_uuid()),
            _ => None,
        })
        .collect()
}

fn encoded_size(encoded: &str) -> u64 {
    u64::try_from(encoded.len()).unwrap_or(u64::MAX)
}

async fn check_unknown_content_against_base(
    connection: &mut PgConnection,
    document: &Document,
    base: RevisionId,
) -> Result<(), PublishRevisionError> {
    if document.check_unknown_content(None).is_ok() {
        return Ok(());
    }
    let stored = repository::load_revision_document(connection, base).await?;
    let base_document = parse_stored_document(base, stored)?;
    document
        .check_unknown_content(Some(&base_document))
        .map_err(PublishRevisionError::InvalidDocument)
}

pub async fn find_article(
    db: &PgPool,
    article: &ArticleLookup,
) -> Result<ArticleRevision, FindArticleError> {
    find_article_revision(db, article, None).await
}

pub async fn find_revision(
    db: &PgPool,
    article: &ArticleLookup,
    revision: RevisionId,
) -> Result<ArticleRevision, FindArticleError> {
    find_article_revision(db, article, Some(revision)).await
}

async fn find_article_revision(
    db: &PgPool,
    article: &ArticleLookup,
    revision: Option<RevisionId>,
) -> Result<ArticleRevision, FindArticleError> {
    let row = repository::find_article_revision(db, article, revision)
        .await?
        .ok_or(FindArticleError::NotFound)?;
    let revision = RevisionMetadata::from(row.revision);
    let document = parse_stored_document(revision.id, row.document)?;

    Ok(ArticleRevision {
        article_id: row.article_id,
        slug: row.slug,
        title: document.title_text(),
        revision,
        document,
    })
}

pub async fn list_revisions(
    db: &PgPool,
    article: &ArticleLookup,
    before: Option<RevisionId>,
    page_size: RevisionPageSize,
) -> Result<RevisionPage, FindArticleError> {
    let article_id = repository::find_article_id(db, article)
        .await?
        .ok_or(FindArticleError::NotFound)?;
    let limit = i64::from(page_size.get()) + 1;
    let page_size = usize::from(page_size.get());
    let mut revisions: Vec<RevisionMetadata> =
        repository::list_revisions(db, article_id, before, limit)
            .await?
            .into_iter()
            .map(RevisionMetadata::from)
            .collect();

    let next_cursor = if revisions.len() > page_size {
        revisions.truncate(page_size);
        revisions.last().map(|revision| revision.id)
    } else {
        None
    };
    Ok(RevisionPage {
        revisions,
        next_cursor,
    })
}

fn parse_stored_document(
    revision: RevisionId,
    stored: Value,
) -> Result<Document, StoredDocumentError> {
    Document::from_value(stored).map_err(|error| StoredDocumentError {
        revision,
        code: error.code(),
    })
}
