// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{Document, DocumentError, DocumentKind, ErrorCode, ValidationLevel};
use serde_json::Value;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    ProfileDocument, ProfileDocumentVisibility, ProfileRevisionId,
    repository::{self, CurrentRevision, ProfileDocumentRow},
};
use crate::{
    accounts::{
        AccountRestricted, ContributionError, IdentityId, Username,
        profiles::repository::lock_profile, require_unrestricted,
    },
    articles::{
        RedactionGeneration, RedactionGuardError, RedactionSubject, check_cleared_presentation,
        check_profile_document_resolved, check_redactions, find_redaction_generation,
    },
    content_language::ContentLanguage,
    document_reads::{DocumentReadPermit, DocumentReads, DocumentReadsBusy},
    licences::{LicenceConsentError, LicenceReference, require_profile_consent},
    media::{
        MediaId, MediaReferenceError, find_profile_document_media, lock_media,
        publish_profile_document_media, referenced_media, unpublish_unused_media,
    },
};

const PROFILE_DOCUMENT_READ_ATTEMPTS: usize = 3;

#[derive(Debug, thiserror::Error)]
#[error(
    "stored profile document {} is not a valid document: {}",
    .revision.as_uuid(),
    .code.as_str()
)]
pub struct StoredProfileDocumentError {
    revision: ProfileRevisionId,
    code: ErrorCode,
}

#[derive(Debug, thiserror::Error)]
pub enum FindProfileDocumentError {
    #[error(transparent)]
    Busy(#[from] DocumentReadsBusy),
    #[error(transparent)]
    StoredDocument(#[from] StoredProfileDocumentError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum PublishProfileDocumentError {
    #[error("the account has no profile")]
    MissingProfile,
    #[error("the profile document has changed since the base revision")]
    Conflict { head: ProfileRevisionId },
    #[error(transparent)]
    InvalidDocument(DocumentError),
    #[error(transparent)]
    Redaction(RedactionGuardError),
    #[error(transparent)]
    StoredDocument(#[from] StoredProfileDocumentError),
    #[error(transparent)]
    Media(MediaReferenceError),
    #[error(transparent)]
    LicenceConsent(LicenceConsentError),
    #[error(transparent)]
    AccountRestricted(#[from] AccountRestricted),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<ContributionError> for PublishProfileDocumentError {
    fn from(error: ContributionError) -> Self {
        match error {
            ContributionError::Restricted(restricted) => restricted.into(),
            ContributionError::Database(error) => Self::Database(error),
        }
    }
}

impl From<RedactionGuardError> for PublishProfileDocumentError {
    fn from(error: RedactionGuardError) -> Self {
        match error {
            RedactionGuardError::Database(error) => Self::Database(error),
            error => Self::Redaction(error),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ChangeProfileDocumentError {
    #[error("the profile has no document")]
    NotFound,
    #[error("the profile document has changed since this revision")]
    Conflict { head: ProfileRevisionId },
    #[error(transparent)]
    Redaction(#[from] RedactionGuardError),
    #[error(transparent)]
    Media(MediaReferenceError),
    #[error(transparent)]
    AccountRestricted(#[from] AccountRestricted),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<ContributionError> for ChangeProfileDocumentError {
    fn from(error: ContributionError) -> Self {
        match error {
            ContributionError::Restricted(restricted) => restricted.into(),
            ContributionError::Database(error) => Self::Database(error),
        }
    }
}

impl From<MediaReferenceError> for PublishProfileDocumentError {
    fn from(error: MediaReferenceError) -> Self {
        match error {
            MediaReferenceError::Database(error) => Self::Database(error),
            error => Self::Media(error),
        }
    }
}

impl From<LicenceConsentError> for PublishProfileDocumentError {
    fn from(error: LicenceConsentError) -> Self {
        match error {
            LicenceConsentError::Database(error) => Self::Database(error),
            error => Self::LicenceConsent(error),
        }
    }
}

impl From<MediaReferenceError> for ChangeProfileDocumentError {
    fn from(error: MediaReferenceError) -> Self {
        match error {
            MediaReferenceError::Database(error) => Self::Database(error),
            error => Self::Media(error),
        }
    }
}

pub(crate) async fn find_own_profile_document(
    connection: &mut PgConnection,
    identity: IdentityId,
) -> Result<Option<ProfileDocument>, FindProfileDocumentError> {
    let generation = find_redaction_generation(&mut *connection, own_subject(identity)).await?;
    let row = repository::find_document(connection, identity).await?;
    Ok(row
        .map(parse_document)
        .transpose()?
        .map(|document| document.with_redaction_generation(generation)))
}

fn own_subject(identity: IdentityId) -> RedactionSubject {
    RedactionSubject::Profile(identity.as_uuid())
}

pub(crate) async fn find_current_profile_document_bytes(
    connection: &mut PgConnection,
    identity: Uuid,
) -> Result<Option<i32>, sqlx::Error> {
    repository::find_document_bytes(connection, identity).await
}

pub(crate) async fn find_current_profile_document_value(
    connection: &mut PgConnection,
    identity: Uuid,
) -> Result<Option<Value>, sqlx::Error> {
    repository::find_document_value(connection, identity).await
}

pub async fn read_public_profile_document<'a>(
    db: &PgPool,
    reads: &'a DocumentReads,
    username: &Username,
) -> Result<Option<(ProfileDocument, DocumentReadPermit<'a>)>, FindProfileDocumentError> {
    read_profile_document(db, reads, ProfileDocumentLookup::Public(username)).await
}

pub async fn read_own_profile_document<'a>(
    db: &PgPool,
    reads: &'a DocumentReads,
    identity: IdentityId,
) -> Result<Option<(ProfileDocument, DocumentReadPermit<'a>)>, FindProfileDocumentError> {
    let generation = find_redaction_generation(db, own_subject(identity)).await?;
    let read = read_profile_document(db, reads, ProfileDocumentLookup::Own(identity)).await?;
    Ok(read.map(|(document, permit)| (document.with_redaction_generation(generation), permit)))
}

#[derive(Clone, Copy)]
enum ProfileDocumentLookup<'a> {
    Public(&'a Username),
    Own(IdentityId),
}

async fn read_profile_document<'a>(
    db: &PgPool,
    reads: &'a DocumentReads,
    lookup: ProfileDocumentLookup<'_>,
) -> Result<Option<(ProfileDocument, DocumentReadPermit<'a>)>, FindProfileDocumentError> {
    for _ in 0..PROFILE_DOCUMENT_READ_ATTEMPTS {
        let size = match lookup {
            ProfileDocumentLookup::Public(username) => {
                repository::find_public_document_size(db, username).await?
            }
            ProfileDocumentLookup::Own(identity) => {
                repository::find_own_document_size(db, identity).await?
            }
        };
        let Some(size) = size else {
            return Ok(None);
        };
        let permit = reads
            .reserve(u64::try_from(size.document_bytes).unwrap_or(u64::MAX))
            .await?;
        let public_only = matches!(lookup, ProfileDocumentLookup::Public(_));
        let row =
            repository::find_document_revision(db, size.identity_id, size.revision_id, public_only)
                .await?;
        if let Some(row) = row {
            return Ok(Some((parse_document(row)?, permit)));
        }
    }
    Err(FindProfileDocumentError::Busy(DocumentReadsBusy))
}

pub(crate) async fn find_profile_document_language(
    connection: &mut PgConnection,
    identity: IdentityId,
    revision: ProfileRevisionId,
) -> Result<Option<ContentLanguage>, sqlx::Error> {
    let language = repository::find_language(connection, identity, revision).await?;
    Ok(language.as_deref().map(ContentLanguage::from_stored))
}

pub(crate) async fn publish_profile_document_in_transaction(
    transaction: &mut PgConnection,
    identity: IdentityId,
    base: Option<ProfileRevisionId>,
    language: ContentLanguage,
    document: &Document,
    licence: Option<&LicenceReference>,
    redaction_generation: RedactionGeneration,
) -> Result<ProfileRevisionId, PublishProfileDocumentError> {
    require_unrestricted(&mut *transaction, identity).await?;
    lock_profile(&mut *transaction, identity)
        .await?
        .ok_or(PublishProfileDocumentError::MissingProfile)?;
    let current = repository::find_current_revision(&mut *transaction, identity).await?;
    if let Some(current) = &current
        && base != Some(current.revision_id)
    {
        return Err(PublishProfileDocumentError::Conflict {
            head: current.revision_id,
        });
    }
    check_redactions(&mut *transaction, identity.as_uuid(), document).await?;
    check_cleared_presentation(
        &mut *transaction,
        own_subject(identity),
        document,
        redaction_generation,
    )
    .await?;
    check_document_against_current(&mut *transaction, identity, document).await?;
    require_profile_consent(&mut *transaction, identity.as_uuid(), licence).await?;

    let revision = ProfileRevisionId::generate();
    repository::replace_document(&mut *transaction, identity, revision, language, document).await?;
    let was_public =
        current.is_some_and(|current| current.visibility == ProfileDocumentVisibility::Public);
    publish_profile_document_media(
        &mut *transaction,
        identity,
        &referenced_media(document),
        was_public,
    )
    .await?;
    Ok(revision)
}

async fn check_document_against_current(
    connection: &mut PgConnection,
    identity: IdentityId,
    document: &Document,
) -> Result<(), PublishProfileDocumentError> {
    let Err(violation) = document
        .check_unknown_content(None)
        .and_then(|()| document.check_canvas_heights(None))
    else {
        return Ok(());
    };
    let current = repository::find_document(connection, identity)
        .await?
        .map(parse_document)
        .transpose()?
        .ok_or(PublishProfileDocumentError::InvalidDocument(violation))?;
    document
        .check_unknown_content(Some(&current.document))
        .and_then(|()| document.check_canvas_heights(Some(&current.document)))
        .map_err(PublishProfileDocumentError::InvalidDocument)
}

pub async fn set_profile_document_visibility(
    db: &PgPool,
    identity: IdentityId,
    visibility: ProfileDocumentVisibility,
) -> Result<(), ChangeProfileDocumentError> {
    let mut transaction = db.begin().await?;
    if visibility == ProfileDocumentVisibility::Public {
        require_unrestricted(&mut transaction, identity).await?;
    }
    let current = lock_current_revision(&mut transaction, identity).await?;
    if current.visibility == visibility {
        return Ok(());
    }
    if visibility == ProfileDocumentVisibility::Public {
        check_profile_document_resolved(&mut transaction, identity.as_uuid()).await?;
    }
    let media = find_profile_document_media(&mut transaction, identity).await?;
    repository::update_visibility(&mut transaction, identity, visibility).await?;
    match visibility {
        ProfileDocumentVisibility::Public => {
            let media: Vec<_> = media.into_iter().map(MediaId::as_uuid).collect();
            publish_profile_document_media(&mut transaction, identity, &media, false).await?;
        }
        ProfileDocumentVisibility::Private => {
            lock_media(&mut transaction, &media).await?;
            unpublish_unused_media(&mut transaction, &media).await?;
        }
    }
    transaction.commit().await?;
    Ok(())
}

pub async fn delete_profile_document(
    db: &PgPool,
    identity: IdentityId,
    expected: ProfileRevisionId,
) -> Result<(), ChangeProfileDocumentError> {
    let mut transaction = db.begin().await?;
    let current = lock_current_revision(&mut transaction, identity).await?;
    if current.revision_id != expected {
        return Err(ChangeProfileDocumentError::Conflict {
            head: current.revision_id,
        });
    }
    let media = find_profile_document_media(&mut transaction, identity).await?;
    lock_media(&mut transaction, &media).await?;
    repository::delete_document(&mut transaction, identity).await?;
    unpublish_unused_media(&mut transaction, &media).await?;
    transaction.commit().await?;
    Ok(())
}

async fn lock_current_revision(
    connection: &mut PgConnection,
    identity: IdentityId,
) -> Result<CurrentRevision, ChangeProfileDocumentError> {
    lock_profile(&mut *connection, identity)
        .await?
        .ok_or(ChangeProfileDocumentError::NotFound)?;
    repository::find_current_revision(connection, identity)
        .await?
        .ok_or(ChangeProfileDocumentError::NotFound)
}

fn parse_document(row: ProfileDocumentRow) -> Result<ProfileDocument, StoredProfileDocumentError> {
    Ok(ProfileDocument {
        revision_id: row.revision_id,
        published_at: row.published_at,
        language: ContentLanguage::from_stored(&row.language),
        visibility: row.visibility,
        licence: LicenceReference::from_stored(row.licence_key, row.licence_terms_version),
        redaction_generation: None,
        document: parse_stored_document(row.revision_id, row.document)?,
    })
}

fn parse_stored_document(
    revision: ProfileRevisionId,
    stored: Value,
) -> Result<Document, StoredProfileDocumentError> {
    Document::from_value_with(stored, DocumentKind::Profile, ValidationLevel::Publication)
        .map(|validated| validated.document)
        .map_err(|error| StoredProfileDocumentError {
            revision,
            code: error.code(),
        })
}
