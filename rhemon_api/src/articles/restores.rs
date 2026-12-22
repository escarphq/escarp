// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::{PgConnection, PgPool};

use super::{
    ArticleLookup, ArticleProtected, ArticleTitle, ArticleTitleError, EditArticleError,
    Publication, PublishedRevision, PublishingAllowanceError, PublishingLimitExceeded,
    PublishingLimits, RevisionId, RevisionSummary,
    limits::reserve_publication,
    previews::record_article_preview,
    protections::require_editable,
    redaction_guard::{
        RedactionGuardError, apply_stored_mappings, check_redactions, reject_redacted_title,
    },
    repository::{self, NewRevision},
    service::{StoredDocumentError, encoded_size, parse_stored_document},
};
use crate::{
    accounts::{AccountRestricted, IdentityId},
    licences::{LicenceConsentError, LicenceReference, require_article_consent},
    media::{
        MediaId, MediaReferenceError, RestoredMediaError, attach_restored_revision_media,
        referenced_media,
    },
};

pub const RESTORES_PER_ACCOUNT: u32 = 10;
const RESTORE_LIMIT_WINDOW: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the account has reached its limit of revision restorations")]
pub struct RestoreLimitExceeded {
    pub retry_after: Duration,
}

#[derive(Debug, thiserror::Error)]
pub enum RestoreRevisionError {
    #[error("the article or revision does not exist")]
    NotFound,
    #[error("the base revision is not the current revision of the article")]
    Conflict { head: RevisionId },
    #[error("the revision is already the current revision of the article")]
    RevisionIsCurrent,
    #[error(transparent)]
    InvalidTitle(#[from] ArticleTitleError),
    #[error(transparent)]
    Redaction(RedactionGuardError),
    #[error(transparent)]
    StoredDocument(#[from] StoredDocumentError),
    #[error(transparent)]
    RestoreLimitExceeded(#[from] RestoreLimitExceeded),
    #[error(transparent)]
    LimitExceeded(PublishingLimitExceeded),
    #[error("the revision references media that has been removed")]
    MediaRemoved(Vec<MediaId>),
    #[error("the revision references media that does not exist or is not available")]
    UnavailableMedia(MediaId),
    #[error("the revision references media that is not ready yet")]
    MediaNotReady(MediaId),
    #[error("the revision references media that is not released for publication")]
    MediaNotReleased(MediaId),
    #[error(transparent)]
    LicenceConsent(LicenceConsentError),
    #[error(transparent)]
    AccountRestricted(#[from] AccountRestricted),
    #[error(transparent)]
    ArticleProtected(#[from] ArticleProtected),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<LicenceConsentError> for RestoreRevisionError {
    fn from(error: LicenceConsentError) -> Self {
        match error {
            LicenceConsentError::Database(error) => Self::Database(error),
            error => Self::LicenceConsent(error),
        }
    }
}

impl From<RedactionGuardError> for RestoreRevisionError {
    fn from(error: RedactionGuardError) -> Self {
        match error {
            RedactionGuardError::Database(error) => Self::Database(error),
            error => Self::Redaction(error),
        }
    }
}

impl From<EditArticleError> for RestoreRevisionError {
    fn from(error: EditArticleError) -> Self {
        match error {
            EditArticleError::Protected(protected) => protected.into(),
            EditArticleError::Database(error) => Self::Database(error),
        }
    }
}

impl From<PublishingAllowanceError> for RestoreRevisionError {
    fn from(error: PublishingAllowanceError) -> Self {
        match error {
            PublishingAllowanceError::LimitExceeded(exceeded) => Self::LimitExceeded(exceeded),
            PublishingAllowanceError::AccountRestricted(restricted) => restricted.into(),
            PublishingAllowanceError::Database(error) => Self::Database(error),
        }
    }
}

impl From<RestoredMediaError> for RestoreRevisionError {
    fn from(error: RestoredMediaError) -> Self {
        match error {
            RestoredMediaError::Removed(media) => Self::MediaRemoved(media),
            RestoredMediaError::Reference(MediaReferenceError::Unavailable(id)) => {
                Self::UnavailableMedia(id)
            }
            RestoredMediaError::Reference(MediaReferenceError::NotReady(id)) => {
                Self::MediaNotReady(id)
            }
            RestoredMediaError::Reference(MediaReferenceError::NotReleased(id)) => {
                Self::MediaNotReleased(id)
            }
            RestoredMediaError::Reference(MediaReferenceError::Database(error)) => {
                Self::Database(error)
            }
        }
    }
}

pub async fn check_restore_allowance(
    db: &PgPool,
    author: IdentityId,
) -> Result<(), RestoreRevisionError> {
    let mut connection = db.acquire().await?;
    ensure_restore_allowance(&mut connection, author).await
}

async fn ensure_restore_allowance(
    connection: &mut PgConnection,
    author: IdentityId,
) -> Result<(), RestoreRevisionError> {
    let usage = repository::find_restore_usage(connection, author, RESTORE_LIMIT_WINDOW).await?;
    if usage.count < i64::from(RESTORES_PER_ACCOUNT) {
        return Ok(());
    }
    let retry_after = usage
        .reset_seconds
        .and_then(|seconds| Duration::try_from_secs_f64(seconds.max(0.0)).ok())
        .unwrap_or(RESTORE_LIMIT_WINDOW);
    Err(RestoreLimitExceeded { retry_after }.into())
}

pub async fn check_restore_preconditions(
    db: &PgPool,
    article: &ArticleLookup,
    revision: RevisionId,
    base: RevisionId,
    actor: IdentityId,
) -> Result<(), RestoreRevisionError> {
    let mut connection = db.acquire().await?;
    let (article, head) = repository::find_restore_head(&mut connection, article, revision)
        .await?
        .ok_or(RestoreRevisionError::NotFound)?;
    require_editable(&mut connection, article, actor).await?;
    ensure_restorable_head(head, base, revision)?;
    let removed = repository::find_removed_document_media(&mut connection, revision).await?;
    if !removed.is_empty() {
        return Err(RestoreRevisionError::MediaRemoved(removed));
    }
    Ok(())
}

fn ensure_restorable_head(
    head: RevisionId,
    base: RevisionId,
    revision: RevisionId,
) -> Result<(), RestoreRevisionError> {
    if head != base {
        return Err(RestoreRevisionError::Conflict { head });
    }
    if head == revision {
        return Err(RestoreRevisionError::RevisionIsCurrent);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn restore_revision(
    db: &PgPool,
    article: &ArticleLookup,
    revision: RevisionId,
    base: RevisionId,
    author: IdentityId,
    summary: &RevisionSummary,
    limits: &PublishingLimits,
    licence: Option<&LicenceReference>,
) -> Result<PublishedRevision, RestoreRevisionError> {
    let stored = repository::find_restorable_document(&mut *db.acquire().await?, article, revision)
        .await?
        .ok_or(RestoreRevisionError::NotFound)?;
    let expected_size = {
        let document = parse_stored_document(revision, stored)?;
        encoded_size(&repository::encode_document(&document)?)
    };
    let new_revision = RevisionId::generate();

    let mut transaction = db.begin().await?;

    reserve_publication(
        &mut transaction,
        author,
        Publication::Revision,
        expected_size,
        limits,
    )
    .await?;
    ensure_restore_allowance(&mut transaction, author).await?;
    let (article_id, head) = repository::lock_article_head(&mut transaction, article)
        .await?
        .ok_or(RestoreRevisionError::NotFound)?;
    require_editable(&mut transaction, article_id, author).await?;
    ensure_restorable_head(head, base, revision)?;
    let stored = repository::find_restorable_document(&mut transaction, article, revision)
        .await?
        .ok_or(RestoreRevisionError::NotFound)?;
    let stored = apply_stored_mappings(&mut transaction, article_id.as_uuid(), stored).await?;
    let document = parse_stored_document(revision, stored)?;
    reject_redacted_title(&document)?;
    check_redactions(&mut transaction, article_id.as_uuid(), &document).await?;
    let title = ArticleTitle::from_document(&document)?;
    let encoded = repository::encode_document(&document)?;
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
            restored_from: Some(revision),
            reverted: None,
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
    attach_restored_revision_media(
        &mut transaction,
        new_revision.as_uuid(),
        revision.as_uuid(),
        author,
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
