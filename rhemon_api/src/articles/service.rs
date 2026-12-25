// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{Document, DocumentError, ErrorCode};
use serde_json::Value;
use sqlx::{PgConnection, PgPool};

use super::{
    ArticleCursor, ArticleId, ArticleLookup, ArticlePage, ArticleProtected, ArticleRevision,
    ArticleSlug, ArticleSummary, ArticleTitle, ArticleTitleError, EditArticleError, PageSize,
    Publication, PublishedRevision, PublishingAllowanceError, PublishingLimitExceeded,
    PublishingLimits, RandomArticle, RevisionId, RevisionMetadata, RevisionPage, RevisionSummary,
    TextKind, TranslationSource,
    addresses::claim_address,
    limits::{
        ArticleCooldown, Publisher, PublisherError, find_article_cooldown, reserve_publisher,
    },
    previews::record_article_preview,
    protections::require_editable,
    redaction_guard::{
        RedactionGeneration, RedactionGuardError, RedactionSubject, check_cleared_presentation,
        check_redactions, copy_markers, find_redaction_generation, reject_redacted_title,
    },
    repository::{self, ArticleRevisionRow, NewRevision, TranslationSourceRow},
    translations::{join_source_group, lock_translation_source},
};
use crate::{
    accounts::{AccountRestricted, BotPublicationError, IdentityId},
    content_language::{ContentLanguage, ContentLanguageFilter},
    document_reads::{DocumentReadPermit, DocumentReads, DocumentReadsBusy},
    licences::{LicenceConsentError, LicenceReference, require_article_consent},
    media::{MediaId, MediaReferenceError, attach_revision_media, referenced_media},
};

#[derive(Debug, thiserror::Error)]
#[error("stored revision {} is not a valid document: {}", .revision.as_uuid(), .code.as_str())]
pub struct StoredDocumentError {
    revision: RevisionId,
    pub(super) code: ErrorCode,
}

#[derive(Debug, thiserror::Error)]
pub enum CreateArticleError {
    #[error("a new article needs a language")]
    LanguageRequired,
    #[error("slug is already taken")]
    SlugTaken,
    #[error(transparent)]
    InvalidTitle(#[from] ArticleTitleError),
    #[error(transparent)]
    InvalidDocument(DocumentError),
    #[error(transparent)]
    Redaction(RedactionGuardError),
    #[error("an article in this language is already linked")]
    TranslationExists { article: ArticleId },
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
    LicenceConsent(LicenceConsentError),
    #[error(transparent)]
    AccountRestricted(#[from] AccountRestricted),
    #[error(transparent)]
    Bot(#[from] BotPublicationError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

enum BaseDocumentError {
    Invalid(DocumentError),
    Stored(StoredDocumentError),
    Database(sqlx::Error),
}

impl From<BaseDocumentError> for CreateArticleError {
    fn from(error: BaseDocumentError) -> Self {
        match error {
            BaseDocumentError::Invalid(error) => Self::InvalidDocument(error),
            BaseDocumentError::Stored(error) => Self::StoredDocument(error),
            BaseDocumentError::Database(error) => Self::Database(error),
        }
    }
}

impl From<BaseDocumentError> for PublishRevisionError {
    fn from(error: BaseDocumentError) -> Self {
        match error {
            BaseDocumentError::Invalid(error) => Self::InvalidDocument(error),
            BaseDocumentError::Stored(error) => Self::StoredDocument(error),
            BaseDocumentError::Database(error) => Self::Database(error),
        }
    }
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

impl From<LicenceConsentError> for CreateArticleError {
    fn from(error: LicenceConsentError) -> Self {
        match error {
            LicenceConsentError::Database(error) => Self::Database(error),
            error => Self::LicenceConsent(error),
        }
    }
}

impl From<LicenceConsentError> for PublishRevisionError {
    fn from(error: LicenceConsentError) -> Self {
        match error {
            LicenceConsentError::Database(error) => Self::Database(error),
            error => Self::LicenceConsent(error),
        }
    }
}

impl From<PublishingAllowanceError> for CreateArticleError {
    fn from(error: PublishingAllowanceError) -> Self {
        match error {
            PublishingAllowanceError::LimitExceeded(exceeded) => Self::LimitExceeded(exceeded),
            PublishingAllowanceError::AccountRestricted(restricted) => restricted.into(),
            PublishingAllowanceError::Database(error) => Self::Database(error),
        }
    }
}

impl From<PublisherError> for CreateArticleError {
    fn from(error: PublisherError) -> Self {
        match error {
            PublisherError::Allowance(error) => error.into(),
            PublisherError::Bot(error) => error.into(),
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
    Redaction(RedactionGuardError),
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
    LicenceConsent(LicenceConsentError),
    #[error(transparent)]
    AccountRestricted(#[from] AccountRestricted),
    #[error(transparent)]
    ArticleProtected(#[from] ArticleProtected),
    #[error(transparent)]
    Bot(#[from] BotPublicationError),
    #[error(transparent)]
    ArticleCooldown(#[from] ArticleCooldown),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<RedactionGuardError> for CreateArticleError {
    fn from(error: RedactionGuardError) -> Self {
        match error {
            RedactionGuardError::Database(error) => Self::Database(error),
            error => Self::Redaction(error),
        }
    }
}

impl From<RedactionGuardError> for PublishRevisionError {
    fn from(error: RedactionGuardError) -> Self {
        match error {
            RedactionGuardError::Database(error) => Self::Database(error),
            error => Self::Redaction(error),
        }
    }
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

impl From<EditArticleError> for PublishRevisionError {
    fn from(error: EditArticleError) -> Self {
        match error {
            EditArticleError::Protected(protected) => protected.into(),
            EditArticleError::Database(error) => Self::Database(error),
        }
    }
}

impl From<PublishingAllowanceError> for PublishRevisionError {
    fn from(error: PublishingAllowanceError) -> Self {
        match error {
            PublishingAllowanceError::LimitExceeded(exceeded) => Self::LimitExceeded(exceeded),
            PublishingAllowanceError::AccountRestricted(restricted) => restricted.into(),
            PublishingAllowanceError::Database(error) => Self::Database(error),
        }
    }
}

impl From<PublisherError> for PublishRevisionError {
    fn from(error: PublisherError) -> Self {
        match error {
            PublisherError::Allowance(error) => error.into(),
            PublisherError::Bot(error) => error.into(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum FindArticleError {
    #[error("the article or revision does not exist")]
    NotFound,
    #[error(transparent)]
    Busy(#[from] DocumentReadsBusy),
    #[error(transparent)]
    StoredDocument(#[from] StoredDocumentError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub(crate) struct NewArticle<'a> {
    pub(crate) publisher: Publisher<'a>,
    pub(crate) slug: &'a ArticleSlug,
    pub(crate) language: ContentLanguage,
    pub(crate) text_kind: Option<TextKind>,
    pub(crate) document: &'a Document,
    pub(crate) summary: &'a RevisionSummary,
    pub(crate) translation_source: Option<RevisionId>,
    pub(crate) licence: Option<&'a LicenceReference>,
    pub(crate) redaction_generation: RedactionGeneration,
}

#[allow(clippy::too_many_arguments)]
pub async fn create_article(
    db: &PgPool,
    author: IdentityId,
    slug: &ArticleSlug,
    language: ContentLanguage,
    text_kind: TextKind,
    document: &Document,
    summary: &RevisionSummary,
    limits: &PublishingLimits,
    licence: Option<&LicenceReference>,
) -> Result<PublishedRevision, CreateArticleError> {
    publish_new_article(
        db,
        &NewArticle {
            publisher: Publisher::Account { author, limits },
            slug,
            language,
            text_kind: Some(text_kind),
            document,
            summary,
            translation_source: None,
            licence,
            redaction_generation: RedactionGeneration::default(),
        },
    )
    .await
}

pub(crate) async fn publish_new_article(
    db: &PgPool,
    article: &NewArticle<'_>,
) -> Result<PublishedRevision, CreateArticleError> {
    let mut transaction = db.begin().await?;
    let published = create_article_in_transaction(&mut transaction, article).await?;
    transaction.commit().await?;
    Ok(published)
}

pub(crate) async fn create_article_in_transaction(
    transaction: &mut PgConnection,
    article: &NewArticle<'_>,
) -> Result<PublishedRevision, CreateArticleError> {
    let &NewArticle {
        publisher,
        slug,
        language,
        text_kind,
        document,
        summary,
        translation_source,
        licence,
        redaction_generation,
    } = article;
    if language == ContentLanguage::UNDETERMINED {
        return Err(CreateArticleError::LanguageRequired);
    }
    reject_redacted_title(document)?;
    let title = ArticleTitle::from_document(document)?;
    let encoded = repository::encode_document(document)?;
    let article_id = ArticleId::generate();
    let revision_id = RevisionId::generate();
    let author = publisher.author();

    reserve_publisher(
        &mut *transaction,
        publisher,
        Publication::Article,
        encoded_size(&encoded),
    )
    .await?;
    let source_article = match translation_source {
        Some(source) => Some(lock_translation_source(&mut *transaction, source).await?),
        None => None,
    };
    let guarded_subject = source_article
        .as_ref()
        .map_or(article_id.as_uuid(), |source| source.id.as_uuid());
    check_redactions(&mut *transaction, guarded_subject, document).await?;
    if let Some(source) = &source_article {
        check_cleared_presentation(
            &mut *transaction,
            RedactionSubject::Article(source.id.as_uuid()),
            document,
            redaction_generation,
        )
        .await?;
    }
    check_document_against_base(&mut *transaction, document, translation_source).await?;
    repository::insert_article(
        &mut *transaction,
        article_id,
        slug,
        language,
        text_kind
            .or(source_article.as_ref().map(|source| source.text_kind))
            .unwrap_or_default(),
        &title,
        revision_id,
    )
    .await?;
    if !claim_address(&mut *transaction, article_id, language, slug.as_str()).await? {
        return Err(CreateArticleError::SlugTaken);
    }
    repository::insert_revision(
        &mut *transaction,
        &NewRevision {
            id: revision_id,
            article_id,
            parent_id: None,
            author,
            summary,
            document: &encoded,
            translation_source,
            restored_from: None,
            reverted: None,
        },
    )
    .await?;
    require_article_consent(
        &mut *transaction,
        author.as_uuid(),
        article_id.as_uuid(),
        revision_id.as_uuid(),
        licence,
    )
    .await?;
    attach_revision_media(
        &mut *transaction,
        revision_id.as_uuid(),
        None,
        author,
        &referenced_media(document),
    )
    .await?;
    record_article_preview(&mut *transaction, article_id, document).await?;
    if let Some(source) = &source_article {
        if let Some(existing) =
            join_source_group(&mut *transaction, source, article_id, language, author).await?
        {
            return Err(CreateArticleError::TranslationExists { article: existing });
        }
        copy_markers(
            &mut *transaction,
            source.id.as_uuid(),
            article_id.as_uuid(),
            document,
        )
        .await?;
    }

    Ok(PublishedRevision {
        article_id,
        revision_id,
        parent_id: None,
        title,
    })
}

#[allow(clippy::too_many_arguments)]
pub async fn publish_revision(
    db: &PgPool,
    article: &ArticleLookup,
    base: RevisionId,
    author: IdentityId,
    document: &Document,
    summary: &RevisionSummary,
    limits: &PublishingLimits,
    licence: Option<&LicenceReference>,
) -> Result<PublishedRevision, PublishRevisionError> {
    publish_revision_as(
        db,
        article,
        base,
        Publisher::Account { author, limits },
        document,
        summary,
        licence,
        RedactionGeneration::default(),
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn publish_revision_as(
    db: &PgPool,
    article: &ArticleLookup,
    base: RevisionId,
    publisher: Publisher<'_>,
    document: &Document,
    summary: &RevisionSummary,
    licence: Option<&LicenceReference>,
    redaction_generation: RedactionGeneration,
) -> Result<PublishedRevision, PublishRevisionError> {
    let mut transaction = db.begin().await?;
    let published = publish_revision_in_transaction(
        &mut transaction,
        article,
        base,
        publisher,
        document,
        summary,
        licence,
        redaction_generation,
    )
    .await?;
    transaction.commit().await?;
    Ok(published)
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn publish_revision_in_transaction(
    transaction: &mut PgConnection,
    article: &ArticleLookup,
    base: RevisionId,
    publisher: Publisher<'_>,
    document: &Document,
    summary: &RevisionSummary,
    licence: Option<&LicenceReference>,
    redaction_generation: RedactionGeneration,
) -> Result<PublishedRevision, PublishRevisionError> {
    reject_redacted_title(document)?;
    let title = ArticleTitle::from_document(document)?;
    let encoded = repository::encode_document(document)?;
    let revision_id = RevisionId::generate();
    let author = publisher.author();

    reserve_publisher(
        &mut *transaction,
        publisher,
        Publication::Revision,
        encoded_size(&encoded),
    )
    .await?;
    let (article, head) = repository::lock_article_head(&mut *transaction, article)
        .await?
        .ok_or(PublishRevisionError::NotFound)?;
    require_editable(&mut *transaction, article, author).await?;
    if let Some(cooldown) = find_article_cooldown(&mut *transaction, publisher, article).await? {
        return Err(cooldown.into());
    }
    if head != base {
        return Err(PublishRevisionError::Conflict { head });
    }
    check_redactions(&mut *transaction, article.as_uuid(), document).await?;
    check_cleared_presentation(
        &mut *transaction,
        RedactionSubject::Article(article.as_uuid()),
        document,
        redaction_generation,
    )
    .await?;
    check_document_against_base(&mut *transaction, document, Some(base)).await?;
    repository::insert_revision(
        &mut *transaction,
        &NewRevision {
            id: revision_id,
            article_id: article,
            parent_id: Some(base),
            author,
            summary,
            document: &encoded,
            translation_source: None,
            restored_from: None,
            reverted: None,
        },
    )
    .await?;
    require_article_consent(
        &mut *transaction,
        author.as_uuid(),
        article.as_uuid(),
        revision_id.as_uuid(),
        licence,
    )
    .await?;
    attach_revision_media(
        &mut *transaction,
        revision_id.as_uuid(),
        Some(base.as_uuid()),
        author,
        &referenced_media(document),
    )
    .await?;
    repository::update_article_head(&mut *transaction, article, revision_id, &title).await?;
    record_article_preview(&mut *transaction, article, document).await?;

    Ok(PublishedRevision {
        article_id: article,
        revision_id,
        parent_id: Some(base),
        title,
    })
}

pub(super) fn encoded_size(encoded: &str) -> u64 {
    u64::try_from(encoded.len()).unwrap_or(u64::MAX)
}

async fn check_document_against_base(
    connection: &mut PgConnection,
    document: &Document,
    base: Option<RevisionId>,
) -> Result<(), BaseDocumentError> {
    let unsupported = match document
        .check_unknown_content(None)
        .and_then(|()| document.check_canvas_heights(None))
    {
        Ok(()) => return Ok(()),
        Err(error) => error,
    };
    let Some(base) = base else {
        return Err(BaseDocumentError::Invalid(unsupported));
    };
    let stored = repository::load_revision_document(connection, base)
        .await
        .map_err(BaseDocumentError::Database)?;
    let base_document = parse_stored_document(base, stored).map_err(BaseDocumentError::Stored)?;
    document
        .check_unknown_content(Some(&base_document))
        .and_then(|()| document.check_canvas_heights(Some(&base_document)))
        .map_err(BaseDocumentError::Invalid)
}

pub(crate) async fn article_exists(
    connection: &mut PgConnection,
    id: ArticleId,
) -> Result<bool, sqlx::Error> {
    let article = repository::find_article_head(connection, &ArticleLookup::Id(id)).await?;
    Ok(article.is_some())
}

pub async fn find_article<'a>(
    db: &PgPool,
    reads: &'a DocumentReads,
    article: &ArticleLookup,
) -> Result<(ArticleRevision, DocumentReadPermit<'a>), FindArticleError> {
    find_article_revision(db, reads, article, None).await
}

pub async fn find_article_redaction_generation(
    db: &PgPool,
    article: &ArticleLookup,
) -> Result<RedactionGeneration, FindArticleError> {
    let mut connection = db.acquire().await?;
    let head = repository::find_article_head(&mut connection, article)
        .await?
        .ok_or(FindArticleError::NotFound)?;
    Ok(find_redaction_generation(
        &mut *connection,
        RedactionSubject::Article(head.id.as_uuid()),
    )
    .await?)
}

pub async fn find_revision<'a>(
    db: &PgPool,
    reads: &'a DocumentReads,
    article: &ArticleLookup,
    revision: RevisionId,
) -> Result<(ArticleRevision, DocumentReadPermit<'a>), FindArticleError> {
    find_article_revision(db, reads, article, Some(revision)).await
}

async fn find_article_revision<'a>(
    db: &PgPool,
    reads: &'a DocumentReads,
    article: &ArticleLookup,
    revision: Option<RevisionId>,
) -> Result<(ArticleRevision, DocumentReadPermit<'a>), FindArticleError> {
    let stored = find_stored_revision(db, article, revision).await?;
    let permit = reads.reserve(stored.size()).await?;
    let article = read_stored_revision(db, stored).await?;
    Ok((article, permit))
}

pub(super) async fn find_published_revision(
    db: &PgPool,
    article: ArticleId,
    revision: RevisionId,
) -> Result<ArticleRevision, FindArticleError> {
    let stored = find_stored_revision(db, &ArticleLookup::Id(article), Some(revision)).await?;
    read_stored_revision(db, stored).await
}

struct StoredRevision {
    row: ArticleRevisionRow,
    source: Option<TranslationSourceRow>,
}

impl StoredRevision {
    fn size(&self) -> u64 {
        stored_size(self.row.document_bytes).max(
            self.source
                .as_ref()
                .map_or(0, |source| stored_size(source.document_bytes)),
        )
    }
}

async fn find_stored_revision(
    db: &PgPool,
    article: &ArticleLookup,
    revision: Option<RevisionId>,
) -> Result<StoredRevision, FindArticleError> {
    let row = repository::find_article_revision(db, article, revision)
        .await?
        .ok_or(FindArticleError::NotFound)?;
    let source = repository::find_translation_source(db, row.article_id).await?;
    Ok(StoredRevision { row, source })
}

async fn read_stored_revision(
    db: &PgPool,
    StoredRevision { row, source }: StoredRevision,
) -> Result<ArticleRevision, FindArticleError> {
    let translation_source = match source {
        Some(source) => Some(read_translation_source(db, source).await?),
        None => None,
    };
    let revision = RevisionMetadata::from(row.revision);
    let stored = repository::load_revision_document(db, revision.id).await?;
    let document = parse_stored_document(revision.id, stored)?;
    Ok(ArticleRevision {
        article_id: row.article_id,
        slug: row.slug,
        language: ContentLanguage::from_stored(&row.language),
        text_kind: TextKind::from_stored(&row.text_kind),
        title: document.title_text(),
        title_redacted: row.title_redacted,
        translation_source,
        revision,
        document,
    })
}

pub(super) fn stored_size(document_bytes: i32) -> u64 {
    u64::try_from(document_bytes).unwrap_or(u64::MAX)
}

async fn read_translation_source(
    db: &PgPool,
    row: TranslationSourceRow,
) -> Result<TranslationSource, sqlx::Error> {
    let stored = repository::load_revision_document(db, row.revision_id).await?;
    let title = match parse_stored_document(row.revision_id, stored) {
        Ok(document) => document.title_text(),
        Err(error) => {
            tracing::warn!(%error, "translation source is read with the current title");
            row.current_title
        }
    };
    Ok(TranslationSource {
        article_id: row.article_id,
        revision_id: row.revision_id,
        language: ContentLanguage::from_stored(&row.language),
        slug: row.slug,
        title,
        created_at: row.created_at,
    })
}

pub async fn list_revisions(
    db: &PgPool,
    article: &ArticleLookup,
    before: Option<RevisionId>,
    page_size: PageSize,
) -> Result<RevisionPage, FindArticleError> {
    let mut transaction = db.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *transaction)
        .await?;
    let head = repository::find_article_head(&mut transaction, article)
        .await?
        .ok_or(FindArticleError::NotFound)?;
    let rows =
        repository::list_revisions(&mut transaction, head.id, before, fetch_limit(page_size))
            .await?;
    transaction.commit().await?;

    let mut revisions: Vec<RevisionMetadata> =
        rows.into_iter().map(RevisionMetadata::from).collect();
    let next_cursor = truncate_to_page(&mut revisions, page_size).map(|revision| revision.id);
    Ok(RevisionPage {
        article_id: head.id,
        slug: head.slug,
        head_revision_id: head.head_revision_id,
        language: ContentLanguage::from_stored(&head.language),
        text_kind: TextKind::from_stored(&head.text_kind),
        title: head.title,
        title_redacted: head.title_redacted,
        revisions,
        next_cursor,
    })
}

pub async fn list_articles(
    db: &PgPool,
    language: Option<&ContentLanguageFilter>,
    after: Option<ArticleCursor>,
    page_size: PageSize,
) -> Result<ArticlePage, sqlx::Error> {
    let mut rows = repository::list_articles(db, language, after, fetch_limit(page_size)).await?;
    let next_cursor = truncate_to_page(&mut rows, page_size).map(|row| ArticleCursor {
        updated_at_micros: row.updated_at_micros,
        article_id: row.article_id,
    });
    Ok(ArticlePage {
        articles: rows.into_iter().map(ArticleSummary::from).collect(),
        next_cursor,
    })
}

pub async fn find_random_article(
    db: &PgPool,
    language: Option<&ContentLanguageFilter>,
) -> Result<Option<RandomArticle>, sqlx::Error> {
    repository::find_random_article(db, language).await
}

pub(super) fn fetch_limit(page_size: PageSize) -> i64 {
    i64::from(page_size.get()) + 1
}

pub(super) fn truncate_to_page<T>(items: &mut Vec<T>, page_size: PageSize) -> Option<&T> {
    let page_size = usize::from(page_size.get());
    if items.len() <= page_size {
        return None;
    }
    items.truncate(page_size);
    items.last()
}

pub(super) fn parse_stored_document(
    revision: RevisionId,
    stored: Value,
) -> Result<Document, StoredDocumentError> {
    Document::from_value(stored).map_err(|error| StoredDocumentError {
        revision,
        code: error.code(),
    })
}
