// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use rhemon_core::document::{
    ChangeId, ChangeOutcome, Document, Revert, UnknownChange, revert_changes,
};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::service::{RevertPreview, load_documents};
use crate::{
    accounts::{AccountRestricted, IdentityId},
    articles::{
        ArticleId, ArticleLookup, ArticleProtected, ArticleReference, ArticleTitle,
        ArticleTitleError, EditArticleError, FindArticleError, Publication, PublishedRevision,
        PublishingAllowanceError, PublishingLimitExceeded, PublishingLimits, RevisionId,
        RevisionSummary, StoredDocumentError,
        limits::reserve_publication,
        previews::record_article_preview,
        protections::require_editable,
        redaction_guard::{RedactionGuardError, check_redactions, reject_redacted_title},
        repository::{self, NewRevision},
        service::{encoded_size, stored_size},
    },
    document_reads::{DocumentReads, DocumentReadsBusy, OwnedDocumentReadPermit},
    licences::{LicenceConsentError, LicenceReference, require_article_consent},
    media::{
        MediaId, MediaReferenceError, RestoredMediaError, attach_reverted_revision_media,
        referenced_media,
    },
};

const BEGIN_READ_SNAPSHOT: &str = "BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY";
const HEAD_COPIES: u64 = 2;

pub struct RevertRequest<'a> {
    pub article: &'a ArticleLookup,
    pub author: IdentityId,
    pub summary: &'a RevisionSummary,
    pub licence: Option<&'a LicenceReference>,
}

#[derive(Debug, thiserror::Error)]
pub enum RevertChangesError {
    #[error("the article or revision does not exist")]
    NotFound,
    #[error("the base revision is not the current revision of the article")]
    Conflict { head: RevisionId },
    #[error(transparent)]
    UnknownChange(#[from] UnknownChange),
    #[error("the changes cannot be reverted without affecting other changes")]
    ChangesConflict(Vec<ChangeOutcome>),
    #[error("the article does not contain the changes any more")]
    NothingToRevert,
    #[error(transparent)]
    InvalidTitle(#[from] ArticleTitleError),
    #[error(transparent)]
    Redaction(RedactionGuardError),
    #[error(transparent)]
    StoredDocument(#[from] StoredDocumentError),
    #[error(transparent)]
    LimitExceeded(PublishingLimitExceeded),
    #[error("the reverted changes reference media that has been removed")]
    MediaRemoved(Vec<MediaId>),
    #[error("the reverted changes reference media that does not exist or is not available")]
    UnavailableMedia(MediaId),
    #[error("the reverted changes reference media that is not ready yet")]
    MediaNotReady(MediaId),
    #[error("the reverted changes reference media that is not released for publication")]
    MediaNotReleased(MediaId),
    #[error(transparent)]
    LicenceConsent(LicenceConsentError),
    #[error(transparent)]
    AccountRestricted(#[from] AccountRestricted),
    #[error(transparent)]
    ArticleProtected(#[from] ArticleProtected),
    #[error(transparent)]
    Busy(#[from] DocumentReadsBusy),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<FindArticleError> for RevertChangesError {
    fn from(error: FindArticleError) -> Self {
        match error {
            FindArticleError::NotFound => Self::NotFound,
            FindArticleError::Busy(busy) => Self::Busy(busy),
            FindArticleError::StoredDocument(error) => Self::StoredDocument(error),
            FindArticleError::Database(error) => Self::Database(error),
        }
    }
}

impl From<LicenceConsentError> for RevertChangesError {
    fn from(error: LicenceConsentError) -> Self {
        match error {
            LicenceConsentError::Database(error) => Self::Database(error),
            error => Self::LicenceConsent(error),
        }
    }
}

impl From<RedactionGuardError> for RevertChangesError {
    fn from(error: RedactionGuardError) -> Self {
        match error {
            RedactionGuardError::Database(error) => Self::Database(error),
            error => Self::Redaction(error),
        }
    }
}

impl From<PublishingAllowanceError> for RevertChangesError {
    fn from(error: PublishingAllowanceError) -> Self {
        match error {
            PublishingAllowanceError::LimitExceeded(exceeded) => Self::LimitExceeded(exceeded),
            PublishingAllowanceError::AccountRestricted(restricted) => restricted.into(),
            PublishingAllowanceError::Database(error) => Self::Database(error),
        }
    }
}

impl From<EditArticleError> for RevertChangesError {
    fn from(error: EditArticleError) -> Self {
        match error {
            EditArticleError::Protected(protected) => protected.into(),
            EditArticleError::Database(error) => Self::Database(error),
        }
    }
}

impl From<RestoredMediaError> for RevertChangesError {
    fn from(error: RestoredMediaError) -> Self {
        let reference = match error {
            RestoredMediaError::Removed(media) => return Self::MediaRemoved(media),
            RestoredMediaError::Reference(reference) => reference,
        };
        match reference {
            MediaReferenceError::Unavailable(id) => Self::UnavailableMedia(id),
            MediaReferenceError::NotReady(id) => Self::MediaNotReady(id),
            MediaReferenceError::NotReleased(id) => Self::MediaNotReleased(id),
            MediaReferenceError::Database(error) => Self::Database(error),
        }
    }
}

pub async fn preview_revert(
    db: &PgPool,
    reads: &DocumentReads,
    article: &ArticleLookup,
    revision: RevisionId,
) -> Result<RevertPreview, RevertChangesError> {
    let computed = compute_revert(db, reads, article, revision, None, None).await?;
    Ok(RevertPreview {
        article: computed.article,
        head: computed.head,
        outcomes: computed.revert.outcomes,
    })
}

struct ComputedRevert {
    article: ArticleReference,
    head: RevisionId,
    parent: RevisionId,
    revert: Revert,
    head_media: Vec<Uuid>,
    redactions: i64,
    permit: OwnedDocumentReadPermit,
}

async fn compute_revert(
    db: &PgPool,
    reads: &DocumentReads,
    article: &ArticleLookup,
    revision: RevisionId,
    base: Option<RevisionId>,
    changes: Option<BTreeSet<ChangeId>>,
) -> Result<ComputedRevert, RevertChangesError> {
    let sizes = find_document_sizes(db, article, revision)
        .await?
        .ok_or(RevertChangesError::NotFound)?;
    let parent = sizes.parent.ok_or(RevertChangesError::NothingToRevert)?;
    require_base(base, sizes.head)?;
    let analysis = reads.begin_comparison().await?;
    let permit = reads
        .reserve_owned(
            stored_size(sizes.head_bytes)
                .saturating_mul(HEAD_COPIES)
                .saturating_add(stored_size(sizes.revision_bytes))
                .saturating_add(stored_size(sizes.parent_bytes.unwrap_or(0))),
        )
        .await?;

    let mut snapshot = db.begin_with(BEGIN_READ_SNAPSHOT).await?;
    let article = repository::find_article_head(&mut snapshot, article)
        .await?
        .ok_or(RevertChangesError::NotFound)?;
    let head = article.head_revision_id;
    require_base(base, head)?;
    if head != sizes.head {
        return Err(RevertChangesError::Busy(DocumentReadsBusy));
    }
    let redactions = count_redactions(&mut snapshot, article.id).await?;
    let stored = load_documents(
        &mut snapshot,
        article.id,
        &[Some(head), Some(parent), Some(revision)],
    )
    .await?;
    snapshot.commit().await?;

    let (revert, head_media, permit) = tokio::task::spawn_blocking(move || {
        let _analysis = analysis;
        let documents: Vec<Document> = stored.parse()?.into_iter().flatten().collect();
        let [head, from, to] = documents.as_slice() else {
            return Err(RevertChangesError::NotFound);
        };
        let revert = revert_changes(head, from, to, changes.as_ref())?;
        Ok((revert, referenced_media(head), permit))
    })
    .await
    .map_err(|error| sqlx::Error::Io(std::io::Error::other(error)))??;
    Ok(ComputedRevert {
        article: ArticleReference::from(article),
        head,
        parent,
        revert,
        head_media,
        redactions,
        permit,
    })
}

fn require_base(base: Option<RevisionId>, head: RevisionId) -> Result<(), RevertChangesError> {
    match base {
        Some(base) if base != head => Err(RevertChangesError::Conflict { head }),
        _ => Ok(()),
    }
}

pub struct PreparedRevert {
    base: RevisionId,
    parent: RevisionId,
    reverted: RevisionId,
    document: Document,
    title: ArticleTitle,
    head_media: Vec<Uuid>,
    redactions: i64,
    permit: OwnedDocumentReadPermit,
}

pub async fn check_article_revertible(
    db: &PgPool,
    article: &ArticleLookup,
    actor: IdentityId,
) -> Result<(), RevertChangesError> {
    let mut connection = db.acquire().await?;
    let article = repository::find_article_head(&mut connection, article)
        .await?
        .ok_or(RevertChangesError::NotFound)?;
    require_editable(&mut connection, article.id, actor).await?;
    Ok(())
}

pub async fn prepare_revert(
    db: &PgPool,
    reads: &DocumentReads,
    article: &ArticleLookup,
    revision: RevisionId,
    base: RevisionId,
    changes: Option<BTreeSet<ChangeId>>,
) -> Result<PreparedRevert, RevertChangesError> {
    let computed = compute_revert(db, reads, article, revision, Some(base), changes).await?;
    if computed.revert.has_conflicts() {
        return Err(RevertChangesError::ChangesConflict(
            computed.revert.outcomes,
        ));
    }
    let document = computed
        .revert
        .document
        .ok_or(RevertChangesError::NothingToRevert)?;
    reject_redacted_title(&document)?;
    let title = ArticleTitle::from_document(&document)?;
    Ok(PreparedRevert {
        base,
        parent: computed.parent,
        reverted: revision,
        document,
        title,
        head_media: computed.head_media,
        redactions: computed.redactions,
        permit: computed.permit,
    })
}

pub async fn publish_revert(
    db: &PgPool,
    prepared: PreparedRevert,
    request: RevertRequest<'_>,
    limits: &PublishingLimits,
) -> Result<PublishedRevision, RevertChangesError> {
    let PreparedRevert {
        base,
        parent,
        reverted,
        document,
        title,
        head_media,
        redactions,
        permit,
    } = prepared;
    let RevertRequest {
        article,
        author,
        summary,
        licence,
    } = request;
    let encoded = repository::encode_document(&document)?;
    let new_revision = RevisionId::generate();
    drop(permit);

    let mut transaction = db.begin().await?;
    reserve_publication(
        &mut transaction,
        author,
        Publication::Revision,
        encoded_size(&encoded),
        limits,
    )
    .await?;
    let (article_id, head) = repository::lock_article_head(&mut transaction, article)
        .await?
        .ok_or(RevertChangesError::NotFound)?;
    require_editable(&mut transaction, article_id, author).await?;
    require_base(Some(base), head)?;
    if count_redactions(&mut transaction, article_id).await? != redactions {
        return Err(RevertChangesError::Busy(DocumentReadsBusy));
    }
    check_redactions(&mut transaction, article_id.as_uuid(), &document).await?;
    repository::insert_revision(
        &mut transaction,
        &NewRevision {
            id: new_revision,
            article_id,
            parent_id: Some(base),
            author,
            summary,
            document: &encoded,
            translation_source: None,
            restored_from: None,
            reverted: Some(reverted),
        },
    )
    .await?;
    require_article_consent(
        &mut transaction,
        author.as_uuid(),
        article_id.as_uuid(),
        new_revision.as_uuid(),
        licence,
    )
    .await?;
    attach_reverted_revision_media(
        &mut transaction,
        new_revision.as_uuid(),
        base.as_uuid(),
        parent.as_uuid(),
        author,
        &head_media,
        &referenced_media(&document),
    )
    .await?;
    repository::update_article_head(&mut transaction, article_id, new_revision, &title).await?;
    record_article_preview(&mut transaction, article_id, &document).await?;
    transaction.commit().await?;

    Ok(PublishedRevision {
        article_id,
        revision_id: new_revision,
        parent_id: Some(base),
        title,
    })
}

#[derive(sqlx::FromRow)]
struct DocumentSizes {
    head: RevisionId,
    parent: Option<RevisionId>,
    head_bytes: i32,
    revision_bytes: i32,
    parent_bytes: Option<i32>,
}

async fn find_document_sizes(
    db: &PgPool,
    article: &ArticleLookup,
    revision: RevisionId,
) -> Result<Option<DocumentSizes>, sqlx::Error> {
    let keys = repository::LookupKeys::from(article);
    sqlx::query_as(
        "SELECT head.id AS head,
                reverted.parent_revision_id AS parent,
                head.document_bytes AS head_bytes,
                reverted.document_bytes AS revision_bytes,
                parent.document_bytes AS parent_bytes
         FROM articles
         JOIN article_revisions AS head ON head.id = articles.head_revision_id
         JOIN article_revisions AS reverted
             ON reverted.article_id = articles.id AND reverted.id = $4
         LEFT JOIN article_revisions AS parent
             ON parent.article_id = articles.id AND parent.id = reverted.parent_revision_id
         WHERE articles.id = COALESCE(
             $1,
             (SELECT article_id FROM article_addresses
                 WHERE language = $2 AND slug = $3 AND redacted_at IS NULL)
         )",
    )
    .bind(keys.id)
    .bind(keys.language)
    .bind(keys.slug)
    .bind(revision)
    .fetch_optional(db)
    .await
}

async fn count_redactions(
    connection: &mut PgConnection,
    article: ArticleId,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM redactions WHERE subject_type = 'article' AND subject_id = $1",
    )
    .bind(article)
    .fetch_one(connection)
    .await
}
