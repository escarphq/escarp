// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{
    CURRENT_SCHEMA_VERSION, Document, DocumentError, ErrorCode, ValidatedDocument, ValidationLevel,
};
use serde_json::Value;
use sqlx::{PgConnection, PgExecutor, PgPool};

use super::{
    Draft, DraftChanges, DraftFilter, DraftId, DraftKind, DraftLimits, DraftMetadata,
    DraftPublication, DraftTarget, DraftUsage, DraftVersion, PublishedDraft, SavedDraft,
    redaction::{
        DraftRewriteError, find_stale_presentation, heal_stale_draft, heal_stale_presentation,
    },
    repository::{self, LockedDraft, NewDraft, ProfilePublicationRow, StoredDraftDocument},
};
use crate::{
    accounts::{
        FindProfileDocumentError, IdentityId, ProfileDocument, ProfileRevisionId,
        PublishProfileDocumentError, find_current_profile_document_bytes,
        find_own_profile_document, find_profile_document_language,
        publish_profile_document_in_transaction, read_own_profile_document,
    },
    articles::{
        ArticleId, ArticleLookup, ArticleSlug, ArticleSlugError, CreateArticleError, NewArticle,
        PublishRevisionError, Publisher, PublishingLimits, RedactionGeneration,
        RedactionGuardError, RedactionSubject, RevisionId, RevisionSummary, TextKind,
        check_cleared_presentation, check_redactions, cleared_after, cleared_between,
        create_article_in_transaction, find_cleared_fields, find_head_document_bytes,
        find_redaction_generation, find_subject_of_revision, lock_subject_for_creation,
        publish_revision_in_transaction,
    },
    content_language::ContentLanguage,
    document_reads::{DocumentReadPermit, DocumentReads, DocumentReadsBusy},
    licences::{ConsentStatus, LicenceReference, article_consent_status, profile_consent_status},
    media::{MediaId, MediaReferenceError, RetainedMedia, referenced_media, replace_draft_media},
};

const MAX_TITLE_CHARACTERS: usize = 300;
const BEGIN_READ_SNAPSHOT: &str = "BEGIN ISOLATION LEVEL REPEATABLE READ, READ ONLY";

#[derive(Debug, thiserror::Error)]
pub enum CreateDraftError {
    #[error(transparent)]
    InvalidDocument(DocumentError),
    #[error("a draft of this article or profile already exists")]
    DraftExists(DraftId),
    #[error("the base revision does not belong to the article")]
    UnknownBaseRevision,
    #[error("the revision to translate does not exist")]
    UnknownTranslationSource,
    #[error("the article to translate needs a language first")]
    UndeterminedTranslationSource { article: ArticleId },
    #[error("the draft quota of the account is exhausted")]
    QuotaExceeded(DraftUsage),
    #[error("the document references media that does not exist or is not available")]
    UnavailableMedia(MediaId),
    #[error(transparent)]
    Redaction(RedactionGuardError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<RedactionGuardError> for CreateDraftError {
    fn from(error: RedactionGuardError) -> Self {
        match error {
            RedactionGuardError::Database(error) => Self::Database(error),
            error => Self::Redaction(error),
        }
    }
}

impl From<RedactionGuardError> for SaveDraftError {
    fn from(error: RedactionGuardError) -> Self {
        match error {
            RedactionGuardError::Database(error) => Self::Database(error),
            error => Self::Redaction(error),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SaveDraftError {
    #[error("the draft does not exist")]
    NotFound,
    #[error("the draft has already been published")]
    Published(PublishedDraft),
    #[error("the draft has changed since this version")]
    Conflict { current: DraftVersion },
    #[error("a redaction has rewritten the draft since this version")]
    RedactionConflict { current: DraftVersion },
    #[error(transparent)]
    InvalidDocument(DocumentError),
    #[error(transparent)]
    Redaction(RedactionGuardError),
    #[error(transparent)]
    Busy(DocumentReadsBusy),
    #[error("the base revision does not belong to the article")]
    UnknownBaseRevision,
    #[error("drafts of new articles have no base revision")]
    BaseRevisionNotApplicable,
    #[error("only drafts of new articles have a slug")]
    SlugNotApplicable,
    #[error("a draft of an existing article has no language of its own")]
    LanguageNotApplicable,
    #[error("a draft of an existing article has no text kind of its own")]
    TextKindNotApplicable,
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
    Published(PublishedDraft),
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
    Published(PublishedDraft),
    #[error("stored draft {} is not a valid document: {}", .draft.as_uuid(), .code.as_str())]
    StoredDocument { draft: DraftId, code: ErrorCode },
    #[error(transparent)]
    Busy(DocumentReadsBusy),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum PublishDraftError {
    #[error("the draft does not exist")]
    NotFound,
    #[error("the draft has already been published with a different request")]
    AlreadyPublished(PublishedDraft),
    #[error("the draft has changed since this version")]
    Conflict { current: DraftVersion },
    #[error("a redaction has rewritten the draft since this version")]
    RedactionConflict { current: DraftVersion },
    #[error(transparent)]
    Busy(DocumentReadsBusy),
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
    PublishProfile(PublishProfileDocumentError),
    #[error(transparent)]
    FindProfile(FindProfileDocumentError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

enum MissingDraft {
    NotFound,
    Published(PublishedDraft),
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

impl From<DraftRewriteError> for SaveDraftError {
    fn from(error: DraftRewriteError) -> Self {
        match error {
            DraftRewriteError::Busy(busy) => Self::Busy(busy),
            DraftRewriteError::Database(error) => Self::Database(error),
        }
    }
}

impl From<DraftRewriteError> for PublishDraftError {
    fn from(error: DraftRewriteError) -> Self {
        match error {
            DraftRewriteError::Busy(busy) => Self::Busy(busy),
            DraftRewriteError::Database(error) => Self::Database(error),
        }
    }
}

impl From<MissingDraft> for SaveDraftError {
    fn from(missing: MissingDraft) -> Self {
        match missing {
            MissingDraft::NotFound => Self::NotFound,
            MissingDraft::Published(published) => Self::Published(published),
        }
    }
}

impl From<MissingDraft> for DeleteDraftError {
    fn from(missing: MissingDraft) -> Self {
        match missing {
            MissingDraft::NotFound => Self::NotFound,
            MissingDraft::Published(published) => Self::Published(published),
        }
    }
}

impl From<MissingDraft> for FindDraftError {
    fn from(missing: MissingDraft) -> Self {
        match missing {
            MissingDraft::NotFound => Self::NotFound,
            MissingDraft::Published(published) => Self::Published(published),
        }
    }
}

pub async fn create_draft(
    db: &PgPool,
    owner: IdentityId,
    mut target: DraftTarget,
    document: Value,
    redaction_generation: RedactionGeneration,
    limits: &DraftLimits,
) -> Result<SavedDraft, CreateDraftError> {
    let validated = Document::from_value_with(
        document,
        target.kind().document_kind(),
        ValidationLevel::Draft,
    )
    .map_err(CreateDraftError::InvalidDocument)?;
    let stored = store_document(&validated.document)?;
    let id = DraftId::generate();

    let mut transaction = db.begin().await?;
    repository::lock_owner_drafts(&mut transaction, owner).await?;
    let usage = repository::find_usage(&mut transaction, owner, None).await?;
    if let Some(exceeded) = exceeded_usage(&usage, 1, stored.bytes, limits) {
        return Err(CreateDraftError::QuotaExceeded(exceeded));
    }
    prepare_target(&mut transaction, owner, &mut target).await?;
    let subject = find_creation_subject(&mut transaction, owner, &target).await?;
    match (&target, subject) {
        (DraftTarget::Profile { .. }, _) => {
            repository::lock_profile_for_creation(&mut transaction, owner).await?;
        }
        (_, Some(article)) => lock_subject_for_creation(&mut transaction, article).await?,
        (_, None) => {}
    }
    check_redactions(
        &mut transaction,
        subject.unwrap_or(id.as_uuid()),
        &validated.document,
    )
    .await?;
    let redaction_generation = match redaction_subject(target.kind(), subject) {
        Some(subject) => {
            check_cleared_presentation(
                &mut transaction,
                subject,
                &validated.document,
                redaction_generation,
            )
            .await?
        }
        None => RedactionGeneration::default(),
    };
    repository::insert_draft(
        &mut transaction,
        &NewDraft {
            id,
            owner,
            kind: target.kind(),
            stored: &stored,
            redaction_generation,
        },
    )
    .await?;
    repository::insert_binding(&mut transaction, id, owner, &target).await?;
    let retained_media = match target {
        DraftTarget::Profile { .. } => RetainedMedia::OwnProfileDocument,
        DraftTarget::Translation {
            source_revision_id, ..
        } => RetainedMedia::ArticleRevision(source_revision_id.as_uuid()),
        DraftTarget::NewArticle { .. } | DraftTarget::Article { .. } => RetainedMedia::None,
    };
    replace_draft_media(
        &mut transaction,
        id.as_uuid(),
        owner,
        &referenced_media(&validated.document),
        retained_media,
    )
    .await?;
    let metadata = read_metadata(&mut transaction, owner, id).await?;
    let licence_consent = find_draft_consent_status(&mut transaction, owner, &metadata).await?;
    transaction.commit().await?;

    Ok(saved(metadata, licence_consent, validated))
}

async fn read_draft_version(
    connection: &mut PgConnection,
    draft: DraftId,
) -> Result<DraftVersion, sqlx::Error> {
    sqlx::query_scalar("SELECT version FROM document_drafts WHERE id = $1")
        .bind(draft)
        .fetch_one(connection)
        .await
}

async fn find_creation_subject(
    connection: &mut PgConnection,
    owner: IdentityId,
    target: &DraftTarget,
) -> Result<Option<uuid::Uuid>, sqlx::Error> {
    match target {
        DraftTarget::NewArticle { .. } => Ok(None),
        DraftTarget::Article { article_id, .. } => Ok(Some(article_id.as_uuid())),
        DraftTarget::Translation {
            source_revision_id, ..
        } => find_subject_of_revision(connection, source_revision_id.as_uuid()).await,
        DraftTarget::Profile { .. } => Ok(Some(owner.as_uuid())),
    }
}

fn redaction_subject(kind: DraftKind, subject: Option<uuid::Uuid>) -> Option<RedactionSubject> {
    let subject = subject?;
    Some(match kind {
        DraftKind::Article => RedactionSubject::Article(subject),
        DraftKind::Profile => RedactionSubject::Profile(subject),
    })
}

async fn find_saving_subject(
    connection: &mut PgConnection,
    owner: IdentityId,
    locked: &LockedDraft,
) -> Result<Option<uuid::Uuid>, sqlx::Error> {
    if locked.kind == DraftKind::Profile {
        return Ok(Some(owner.as_uuid()));
    }
    if let Some(article) = locked.article_id {
        return Ok(Some(article.as_uuid()));
    }
    match locked.translation_source_revision_id {
        Some(source) => find_subject_of_revision(connection, source.as_uuid()).await,
        None => Ok(None),
    }
}

async fn prepare_target(
    connection: &mut PgConnection,
    owner: IdentityId,
    target: &mut DraftTarget,
) -> Result<(), CreateDraftError> {
    match target {
        DraftTarget::NewArticle { .. } => {}
        DraftTarget::Translation {
            source_revision_id, ..
        } => {
            let (article, language) =
                repository::find_article_of_revision(connection, *source_revision_id)
                    .await?
                    .ok_or(CreateDraftError::UnknownTranslationSource)?;
            if ContentLanguage::from_stored(&language) == ContentLanguage::UNDETERMINED {
                return Err(CreateDraftError::UndeterminedTranslationSource { article });
            }
        }
        DraftTarget::Article {
            article_id,
            base_revision_id,
        } => {
            if let Some(existing) =
                repository::find_article_draft(connection, owner, *article_id).await?
            {
                return Err(CreateDraftError::DraftExists(existing));
            }
            if !repository::revision_belongs_to_article(connection, *article_id, *base_revision_id)
                .await?
            {
                return Err(CreateDraftError::UnknownBaseRevision);
            }
        }
        DraftTarget::Profile {
            base_revision_id,
            language,
        } => {
            if let Some(existing) = repository::find_profile_draft(connection, owner).await? {
                return Err(CreateDraftError::DraftExists(existing));
            }
            if let (None, Some(base)) = (&language, *base_revision_id) {
                *language = find_profile_document_language(connection, owner, base).await?;
            }
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn save_draft(
    db: &PgPool,
    reads: &DocumentReads,
    owner: IdentityId,
    draft: DraftId,
    expected: DraftVersion,
    document: Value,
    changes: DraftChanges,
    redaction_generation: RedactionGeneration,
    limits: &DraftLimits,
) -> Result<SavedDraft, SaveDraftError> {
    let Some(kind) = repository::find_kind(db, owner, draft).await? else {
        let mut connection = db.acquire().await?;
        return Err(find_missing_draft(&mut connection, owner, draft)
            .await?
            .into());
    };
    let validated =
        Document::from_value_with(document, kind.document_kind(), ValidationLevel::Draft)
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
        return Err(if locked.is_redacted_after(expected) {
            SaveDraftError::RedactionConflict {
                current: locked.version,
            }
        } else {
            SaveDraftError::Conflict {
                current: locked.version,
            }
        });
    }
    let subject = find_saving_subject(&mut transaction, owner, &locked).await?;
    if let Some(subject) = subject
        && heal_stored_draft(&mut transaction, reads, draft, subject, locked.kind).await?
    {
        let current = read_draft_version(&mut transaction, draft).await?;
        transaction.commit().await?;
        return Err(SaveDraftError::RedactionConflict { current });
    }
    check_redactions(
        &mut transaction,
        subject.unwrap_or(draft.as_uuid()),
        &validated.document,
    )
    .await?;
    let redaction_generation = match redaction_subject(locked.kind, subject) {
        Some(subject) => {
            check_cleared_presentation(
                &mut transaction,
                subject,
                &validated.document,
                redaction_generation,
            )
            .await?
        }
        None => RedactionGeneration::default(),
    };
    if stored.bytes > locked.document_bytes {
        let usage = repository::find_usage(&mut transaction, owner, Some(draft)).await?;
        if let Some(exceeded) = exceeded_usage(&usage, 0, stored.bytes, limits) {
            return Err(SaveDraftError::QuotaExceeded(exceeded));
        }
    }
    match locked.kind {
        DraftKind::Article => {
            change_article_binding(&mut transaction, draft, &locked, &changes).await?;
        }
        DraftKind::Profile => {
            change_profile_binding(&mut transaction, draft, &changes).await?;
        }
    }
    repository::update_document(&mut transaction, draft, &stored, redaction_generation).await?;
    let retained_media = match (locked.kind, locked.translation_source_revision_id) {
        (DraftKind::Profile, _) => RetainedMedia::OwnProfileDocument,
        (DraftKind::Article, Some(source)) => RetainedMedia::ArticleRevision(source.as_uuid()),
        (DraftKind::Article, None) => RetainedMedia::None,
    };
    replace_draft_media(
        &mut transaction,
        draft.as_uuid(),
        owner,
        &referenced_media(&validated.document),
        retained_media,
    )
    .await?;
    let metadata = read_metadata(&mut transaction, owner, draft).await?;
    let licence_consent = find_draft_consent_status(&mut transaction, owner, &metadata).await?;
    transaction.commit().await?;

    Ok(saved(metadata, licence_consent, validated))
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

pub struct DraftHeadReservation<'a> {
    reserved_bytes: Option<i32>,
    _permit: Option<DocumentReadPermit<'a>>,
}

pub async fn find_draft(
    db: &PgPool,
    reads: &DocumentReads,
    owner: IdentityId,
    draft: DraftId,
) -> Result<Draft, FindDraftError> {
    let head = reserve_draft_head(db, reads, owner, draft).await?;
    read_draft(db, &head, owner, draft).await
}

pub async fn reserve_draft_head<'a>(
    db: &PgPool,
    reads: &'a DocumentReads,
    owner: IdentityId,
    draft: DraftId,
) -> Result<DraftHeadReservation<'a>, FindDraftError> {
    let unreserved = DraftHeadReservation {
        reserved_bytes: None,
        _permit: None,
    };
    let mut connection = db.acquire().await?;
    let Some((subject, stored)) =
        repository::find_draft_subject(&mut *connection, owner, draft).await?
    else {
        return Ok(unreserved);
    };
    let records = find_cleared_fields(&mut *connection, subject).await?;
    if cleared_after(&records, stored).is_empty() {
        return Ok(unreserved);
    }
    let head_bytes = find_subject_bytes(&mut connection, subject)
        .await?
        .unwrap_or(0);
    drop(connection);
    let permit = reads
        .reserve(u64::try_from(head_bytes).unwrap_or(u64::MAX))
        .await
        .map_err(FindDraftError::Busy)?;
    Ok(DraftHeadReservation {
        reserved_bytes: Some(head_bytes),
        _permit: Some(permit),
    })
}

async fn find_subject_bytes(
    connection: &mut PgConnection,
    subject: RedactionSubject,
) -> Result<Option<i32>, sqlx::Error> {
    match subject {
        RedactionSubject::Article(article) => find_head_document_bytes(connection, article).await,
        RedactionSubject::Profile(identity) => {
            find_current_profile_document_bytes(connection, identity).await
        }
    }
}

pub async fn read_draft(
    db: &PgPool,
    head: &DraftHeadReservation<'_>,
    owner: IdentityId,
    draft: DraftId,
) -> Result<Draft, FindDraftError> {
    let mut snapshot = db.begin_with(BEGIN_READ_SNAPSHOT).await?;
    let Some(row) = repository::find_draft(&mut *snapshot, owner, draft).await? else {
        return Err(find_missing_draft(&mut snapshot, owner, draft)
            .await?
            .into());
    };
    let (metadata, document, stored_generation) = row.into_parts();
    let validated = Document::from_value_with(
        document,
        metadata.kind.document_kind(),
        ValidationLevel::Draft,
    )
    .map_err(|error| FindDraftError::StoredDocument {
        draft,
        code: error.code(),
    })?;
    let redaction_generation =
        match redaction_subject(metadata.kind, draft_subject(owner, &metadata)) {
            Some(subject) => {
                find_served_generation(
                    &mut snapshot,
                    head,
                    subject,
                    &validated.document,
                    stored_generation,
                )
                .await?
            }
            None => RedactionGeneration::default(),
        };
    snapshot.commit().await?;
    let licence_consent =
        find_draft_consent_status(&mut *db.acquire().await?, owner, &metadata).await?;
    Ok(Draft {
        metadata,
        licence_consent,
        redaction_generation,
        document: validated.document,
        diagnostics: validated.diagnostics,
        diagnostics_truncated: validated.diagnostics_truncated,
    })
}

async fn heal_stored_draft(
    connection: &mut PgConnection,
    reads: &DocumentReads,
    draft: DraftId,
    subject: uuid::Uuid,
    kind: DraftKind,
) -> Result<bool, DraftRewriteError> {
    let healed = heal_stale_draft(connection, reads, draft, subject, kind).await?;
    Ok(heal_stale_presentation(connection, reads, draft, subject, kind).await? || healed)
}

async fn find_served_generation(
    connection: &mut PgConnection,
    head: &DraftHeadReservation<'_>,
    subject: RedactionSubject,
    document: &Document,
    stored: RedactionGeneration,
) -> Result<RedactionGeneration, FindDraftError> {
    let current = find_redaction_generation(&mut *connection, subject).await?;
    let cleared = cleared_between(
        &find_cleared_fields(&mut *connection, subject).await?,
        stored,
        current,
    );
    if cleared.within(&document.held_presentation()).is_empty() {
        return Ok(current);
    }
    let head_bytes = find_subject_bytes(connection, subject).await?.unwrap_or(0);
    if head
        .reserved_bytes
        .is_none_or(|reserved| head_bytes > reserved)
    {
        return Ok(stored);
    }
    let stale = find_stale_presentation(connection, subject, document, &cleared).await?;
    Ok(if stale.is_some() { stored } else { current })
}

fn draft_subject(owner: IdentityId, metadata: &DraftMetadata) -> Option<uuid::Uuid> {
    match metadata.kind {
        DraftKind::Profile => Some(owner.as_uuid()),
        DraftKind::Article => metadata
            .article_id
            .or(metadata.translation_source.map(|source| source.article_id))
            .map(|article| article.as_uuid()),
    }
}

pub async fn list_drafts(
    db: &PgPool,
    owner: IdentityId,
    filter: DraftFilter,
) -> Result<Vec<DraftMetadata>, sqlx::Error> {
    repository::list_drafts(db, owner, filter).await
}

#[allow(clippy::too_many_arguments)]
pub async fn publish_draft(
    db: &PgPool,
    reads: &DocumentReads,
    owner: IdentityId,
    draft: DraftId,
    expected: DraftVersion,
    summary: &RevisionSummary,
    limits: &PublishingLimits,
    licence: Option<&LicenceReference>,
) -> Result<DraftPublication, PublishDraftError> {
    let mut transaction = db.begin().await?;
    let Some(locked) = repository::lock_draft(&mut transaction, owner, draft).await? else {
        return find_publication_replay(&mut *transaction, owner, draft, expected, summary)
            .await?
            .ok_or(PublishDraftError::NotFound);
    };
    if locked.kind != DraftKind::Article {
        return Err(PublishDraftError::NotFound);
    }
    if locked.version != expected {
        return Err(if locked.is_redacted_after(expected) {
            PublishDraftError::RedactionConflict {
                current: locked.version,
            }
        } else {
            PublishDraftError::Conflict {
                current: locked.version,
            }
        });
    }
    if locked.kind == DraftKind::Article {
        let subject = find_saving_subject(&mut transaction, owner, &locked).await?;
        if let Some(subject) = subject
            && heal_stored_draft(&mut transaction, reads, draft, subject, DraftKind::Article)
                .await?
        {
            let current = read_draft_version(&mut transaction, draft).await?;
            transaction.commit().await?;
            return Err(PublishDraftError::RedactionConflict { current });
        }
    }
    let stored = repository::load_document(&mut transaction, draft).await?;
    let document = match Document::from_value(stored) {
        Ok(document) => document,
        Err(error) => {
            return Err(
                classify_unpublishable(&mut transaction, draft, DraftKind::Article, error).await,
            );
        }
    };
    let published = match (locked.article_id, locked.base_revision_id) {
        (Some(article_id), Some(base)) => publish_revision_in_transaction(
            &mut transaction,
            &ArticleLookup::Id(article_id),
            RevisionId::from(base),
            Publisher::Account {
                author: owner,
                limits,
            },
            &document,
            summary,
            licence,
            locked.redaction_generation,
        )
        .await
        .map_err(PublishDraftError::Publish)?,
        _ => {
            let slug = locked
                .proposed_slug
                .as_deref()
                .ok_or(PublishDraftError::SlugRequired)?;
            let slug =
                ArticleSlug::parse_for_claim(slug).map_err(PublishDraftError::InvalidSlug)?;
            create_article_in_transaction(
                &mut transaction,
                &NewArticle {
                    publisher: Publisher::Account {
                        author: owner,
                        limits,
                    },
                    slug: &slug,
                    language: draft_language(&locked),
                    text_kind: locked.text_kind.as_deref().map(TextKind::from_stored),
                    document: &document,
                    summary,
                    translation_source: locked.translation_source_revision_id,
                    licence,
                    redaction_generation: locked.redaction_generation,
                },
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

pub async fn publish_profile_draft(
    db: &PgPool,
    reads: &DocumentReads,
    owner: IdentityId,
    draft: DraftId,
    expected: DraftVersion,
    licence: Option<&LicenceReference>,
) -> Result<ProfileDocument, PublishDraftError> {
    let mut transaction = db.begin().await?;
    let Some(locked) = repository::lock_draft(&mut transaction, owner, draft).await? else {
        return find_profile_publication_replay(&mut transaction, owner, draft, expected)
            .await?
            .ok_or(PublishDraftError::NotFound);
    };
    if locked.kind != DraftKind::Profile {
        return Err(PublishDraftError::NotFound);
    }
    if locked.version != expected {
        return Err(if locked.is_redacted_after(expected) {
            PublishDraftError::RedactionConflict {
                current: locked.version,
            }
        } else {
            PublishDraftError::Conflict {
                current: locked.version,
            }
        });
    }
    if heal_stored_draft(
        &mut transaction,
        reads,
        draft,
        owner.as_uuid(),
        DraftKind::Profile,
    )
    .await?
    {
        let current = read_draft_version(&mut transaction, draft).await?;
        transaction.commit().await?;
        return Err(PublishDraftError::RedactionConflict { current });
    }
    let stored = repository::load_document(&mut transaction, draft).await?;
    let document = match Document::from_value_with(
        stored,
        DraftKind::Profile.document_kind(),
        ValidationLevel::Publication,
    ) {
        Ok(validated) => validated.document,
        Err(error) => {
            return Err(
                classify_unpublishable(&mut transaction, draft, DraftKind::Profile, error).await,
            );
        }
    };
    let revision = publish_profile_document_in_transaction(
        &mut transaction,
        owner,
        locked.base_revision_id.map(ProfileRevisionId::from),
        draft_language(&locked),
        &document,
        licence,
        locked.redaction_generation,
    )
    .await
    .map_err(PublishDraftError::PublishProfile)?;
    repository::insert_profile_publication(&mut transaction, draft, owner, expected, revision)
        .await?;
    repository::delete_draft(&mut transaction, draft).await?;
    let published = find_own_profile_document(&mut transaction, owner)
        .await
        .map_err(PublishDraftError::FindProfile)?
        .ok_or(sqlx::Error::RowNotFound)?;
    transaction.commit().await?;
    Ok(published)
}

fn draft_language(draft: &LockedDraft) -> ContentLanguage {
    draft
        .language
        .as_deref()
        .map_or(ContentLanguage::UNDETERMINED, ContentLanguage::from_stored)
}

async fn find_profile_publication_replay(
    connection: &mut PgConnection,
    owner: IdentityId,
    draft: DraftId,
    expected: DraftVersion,
) -> Result<Option<ProfileDocument>, PublishDraftError> {
    let Some(publication) =
        repository::find_profile_publication(&mut *connection, owner, draft).await?
    else {
        return Ok(None);
    };
    let publication = check_profile_replay_version(publication, expected)?;
    let current = find_own_profile_document(connection, owner)
        .await
        .map_err(PublishDraftError::FindProfile)?;
    match current {
        Some(current) if current.revision_id == publication.revision_id => Ok(Some(current)),
        _ => Err(profile_already_published(&publication)),
    }
}

pub async fn read_profile_publication_replay<'a>(
    db: &PgPool,
    reads: &'a DocumentReads,
    owner: IdentityId,
    draft: DraftId,
    expected: DraftVersion,
) -> Result<Option<(ProfileDocument, DocumentReadPermit<'a>)>, PublishDraftError> {
    let Some(publication) = repository::find_profile_publication(db, owner, draft).await? else {
        return Ok(None);
    };
    let publication = check_profile_replay_version(publication, expected)?;
    let current = read_own_profile_document(db, reads, owner)
        .await
        .map_err(PublishDraftError::FindProfile)?;
    match current {
        Some((current, read)) if current.revision_id == publication.revision_id => {
            Ok(Some((current, read)))
        }
        _ => Err(profile_already_published(&publication)),
    }
}

fn check_profile_replay_version(
    publication: ProfilePublicationRow,
    expected: DraftVersion,
) -> Result<ProfilePublicationRow, PublishDraftError> {
    if publication.draft_version == expected {
        Ok(publication)
    } else {
        Err(profile_already_published(&publication))
    }
}

fn profile_already_published(publication: &ProfilePublicationRow) -> PublishDraftError {
    PublishDraftError::AlreadyPublished(PublishedDraft::Profile {
        revision_id: publication.revision_id,
    })
}

pub async fn find_draft_kind(
    db: &PgPool,
    owner: IdentityId,
    draft: DraftId,
) -> Result<Option<DraftKind>, sqlx::Error> {
    if let Some(kind) = repository::find_kind(db, owner, draft).await? {
        return Ok(Some(kind));
    }
    let mut connection = db.acquire().await?;
    let published = repository::find_published_draft(&mut connection, owner, draft).await?;
    Ok(published.map(|published| match published {
        PublishedDraft::Article { .. } => DraftKind::Article,
        PublishedDraft::Profile { .. } => DraftKind::Profile,
    }))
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
        return Err(PublishDraftError::AlreadyPublished(
            PublishedDraft::Article {
                article_id: publication.article_id,
                revision_id: publication.revision_id,
            },
        ));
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
    kind: DraftKind,
    error: DocumentError,
) -> PublishDraftError {
    let stored = match repository::load_document(connection, draft).await {
        Ok(stored) => stored,
        Err(error) => return PublishDraftError::Database(error),
    };
    match Document::from_value_with(stored, kind.document_kind(), ValidationLevel::Draft) {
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
        match repository::find_published_draft(connection, owner, draft).await? {
            Some(published) => MissingDraft::Published(published),
            None => MissingDraft::NotFound,
        },
    )
}

async fn change_article_binding(
    connection: &mut PgConnection,
    draft: DraftId,
    locked: &LockedDraft,
    changes: &DraftChanges,
) -> Result<(), SaveDraftError> {
    if changes.language.is_some() && locked.article_id.is_some() {
        return Err(SaveDraftError::LanguageNotApplicable);
    }
    if changes.text_kind.is_some() && locked.article_id.is_some() {
        return Err(SaveDraftError::TextKindNotApplicable);
    }
    if changes.slug.is_some() && locked.article_id.is_some() {
        return Err(SaveDraftError::SlugNotApplicable);
    }
    if let Some(base) = changes.base_revision_id.map(RevisionId::from) {
        let Some(article) = locked.article_id else {
            return Err(SaveDraftError::BaseRevisionNotApplicable);
        };
        if !repository::revision_belongs_to_article(connection, article, base).await? {
            return Err(SaveDraftError::UnknownBaseRevision);
        }
        repository::update_base_revision(connection, draft, base).await?;
    }
    if let Some(slug) = &changes.slug {
        repository::update_proposed_slug(connection, draft, slug).await?;
    }
    if let Some(language) = changes.language {
        repository::update_article_draft_language(connection, draft, language).await?;
    }
    if let Some(text_kind) = changes.text_kind {
        repository::update_article_draft_text_kind(connection, draft, text_kind).await?;
    }
    Ok(())
}

async fn change_profile_binding(
    connection: &mut PgConnection,
    draft: DraftId,
    changes: &DraftChanges,
) -> Result<(), SaveDraftError> {
    if changes.slug.is_some() {
        return Err(SaveDraftError::SlugNotApplicable);
    }
    if changes.text_kind.is_some() {
        return Err(SaveDraftError::TextKindNotApplicable);
    }
    repository::update_profile_binding(
        connection,
        draft,
        changes.base_revision_id,
        changes.language,
    )
    .await?;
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

async fn find_draft_consent_status(
    connection: &mut PgConnection,
    owner: IdentityId,
    metadata: &DraftMetadata,
) -> Result<ConsentStatus, sqlx::Error> {
    match (metadata.kind, metadata.article_id) {
        (DraftKind::Profile, _) => profile_consent_status(connection, owner.as_uuid()).await,
        (DraftKind::Article, Some(article)) => {
            article_consent_status(connection, owner.as_uuid(), article.as_uuid()).await
        }
        (DraftKind::Article, None) => Ok(ConsentStatus::missing()),
    }
}

fn saved(
    metadata: DraftMetadata,
    licence_consent: ConsentStatus,
    validated: ValidatedDocument,
) -> SavedDraft {
    SavedDraft {
        metadata,
        licence_consent,
        diagnostics: validated.diagnostics,
        diagnostics_truncated: validated.diagnostics_truncated,
    }
}
