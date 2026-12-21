// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{CURRENT_SCHEMA_VERSION, Document};
use serde_json::Value;
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use super::{ProfileDocumentVisibility, ProfileRevisionId};
use crate::{
    accounts::{IdentityId, Username, profiles::repository::identity_is_visible},
    content_language::ContentLanguage,
    licences::{CURRENT_LICENCE_KEY, CURRENT_TERMS_VERSION},
};

#[derive(sqlx::FromRow)]
pub(super) struct ProfileDocumentRow {
    pub(super) revision_id: ProfileRevisionId,
    pub(super) published_at: String,
    pub(super) language: String,
    pub(super) visibility: ProfileDocumentVisibility,
    pub(super) document: Value,
    pub(super) licence_key: Option<String>,
    pub(super) licence_terms_version: Option<String>,
}

#[derive(sqlx::FromRow)]
pub(super) struct StoredDocumentSize {
    pub(super) identity_id: IdentityId,
    pub(super) revision_id: ProfileRevisionId,
    pub(super) document_bytes: i32,
}

#[derive(sqlx::FromRow)]
pub(super) struct CurrentRevision {
    pub(super) revision_id: ProfileRevisionId,
    pub(super) visibility: ProfileDocumentVisibility,
}

pub(super) async fn find_document(
    executor: impl PgExecutor<'_>,
    identity: IdentityId,
) -> Result<Option<ProfileDocumentRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT revision_id, language, visibility, document, licence_key, licence_terms_version,
                to_char(published_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                    AS published_at
         FROM profile_documents
         WHERE identity_id = $1",
    )
    .bind(identity)
    .fetch_optional(executor)
    .await
}

pub(super) async fn find_own_document_size(
    executor: impl PgExecutor<'_>,
    identity: IdentityId,
) -> Result<Option<StoredDocumentSize>, sqlx::Error> {
    sqlx::query_as(
        "SELECT identity_id, revision_id, document_bytes
         FROM profile_documents
         WHERE identity_id = $1",
    )
    .bind(identity)
    .fetch_optional(executor)
    .await
}

pub(super) async fn find_public_document_size(
    executor: impl PgExecutor<'_>,
    username: &Username,
) -> Result<Option<StoredDocumentSize>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT profile_documents.identity_id, profile_documents.revision_id,
                profile_documents.document_bytes
         FROM identities
         JOIN profile_documents ON profile_documents.identity_id = identities.id
         LEFT JOIN users ON users.id = identities.id
         WHERE identities.username = $1
           AND profile_documents.visibility = 'public'
           AND ",
        identity_is_visible!()
    ))
    .bind(username.as_str())
    .fetch_optional(executor)
    .await
}

pub(super) async fn find_document_revision(
    executor: impl PgExecutor<'_>,
    identity: IdentityId,
    revision: ProfileRevisionId,
    public_only: bool,
) -> Result<Option<ProfileDocumentRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT revision_id, language, visibility, document, licence_key, licence_terms_version,
                to_char(published_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                    AS published_at
         FROM profile_documents
         WHERE identity_id = $1
           AND revision_id = $2
           AND (NOT $3 OR visibility = 'public')",
    )
    .bind(identity)
    .bind(revision)
    .bind(public_only)
    .fetch_optional(executor)
    .await
}

pub(super) async fn find_current_revision(
    connection: &mut PgConnection,
    identity: IdentityId,
) -> Result<Option<CurrentRevision>, sqlx::Error> {
    sqlx::query_as("SELECT revision_id, visibility FROM profile_documents WHERE identity_id = $1")
        .bind(identity)
        .fetch_optional(connection)
        .await
}

pub(super) async fn find_language(
    connection: &mut PgConnection,
    identity: IdentityId,
    revision: ProfileRevisionId,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT language FROM profile_documents WHERE identity_id = $1 AND revision_id = $2",
    )
    .bind(identity)
    .bind(revision)
    .fetch_optional(connection)
    .await
}

pub(super) async fn replace_document(
    connection: &mut PgConnection,
    identity: IdentityId,
    revision: ProfileRevisionId,
    language: ContentLanguage,
    document: &Document,
) -> Result<(), sqlx::Error> {
    let encoded =
        serde_json::to_string(document).map_err(|error| sqlx::Error::Encode(Box::new(error)))?;
    let schema_version = i32::try_from(CURRENT_SCHEMA_VERSION)
        .map_err(|error| sqlx::Error::Encode(Box::new(error)))?;
    sqlx::query(
        "INSERT INTO profile_documents
             (identity_id, revision_id, language, visibility, schema_version, document,
              licence_key, licence_terms_version, published_at, visibility_changed_at)
         SELECT $1, $2, $3, 'public', $4, $5::jsonb, $6, $7, published.at, published.at
         FROM (SELECT clock_timestamp() AS at) AS published
         ON CONFLICT (identity_id) DO UPDATE
         SET revision_id = EXCLUDED.revision_id,
             language = EXCLUDED.language,
             visibility = EXCLUDED.visibility,
             schema_version = EXCLUDED.schema_version,
             document = EXCLUDED.document,
             licence_key = EXCLUDED.licence_key,
             licence_terms_version = EXCLUDED.licence_terms_version,
             published_at = EXCLUDED.published_at,
             visibility_changed_at = EXCLUDED.visibility_changed_at",
    )
    .bind(identity)
    .bind(revision)
    .bind(language.as_str())
    .bind(schema_version)
    .bind(encoded)
    .bind(CURRENT_LICENCE_KEY)
    .bind(CURRENT_TERMS_VERSION)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn update_visibility(
    connection: &mut PgConnection,
    identity: IdentityId,
    visibility: ProfileDocumentVisibility,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE profile_documents SET visibility = $2, visibility_changed_at = clock_timestamp()
         WHERE identity_id = $1",
    )
    .bind(identity)
    .bind(visibility)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn delete_document(
    connection: &mut PgConnection,
    identity: IdentityId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM profile_documents WHERE identity_id = $1")
        .bind(identity)
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn find_document_bytes(
    connection: &mut PgConnection,
    identity: Uuid,
) -> Result<Option<i32>, sqlx::Error> {
    sqlx::query_scalar("SELECT document_bytes FROM profile_documents WHERE identity_id = $1")
        .bind(identity)
        .fetch_optional(connection)
        .await
}

pub(super) async fn find_document_value(
    connection: &mut PgConnection,
    identity: Uuid,
) -> Result<Option<Value>, sqlx::Error> {
    sqlx::query_scalar("SELECT document FROM profile_documents WHERE identity_id = $1")
        .bind(identity)
        .fetch_optional(connection)
        .await
}
