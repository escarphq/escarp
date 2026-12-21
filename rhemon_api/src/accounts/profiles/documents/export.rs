// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use serde_json::value::RawValue;
use sqlx::{PgPool, types::Json};

use super::ProfileDocumentVisibility;
use crate::{
    accounts::IdentityId,
    articles::{RedactionGuardError, check_profile_document_resolved},
    moderation::utc_timestamp,
};

#[derive(Serialize, sqlx::FromRow)]
pub(crate) struct ExportedProfileDocument {
    language: String,
    visibility: ProfileDocumentVisibility,
    updated_at: String,
    document: Option<Json<Box<RawValue>>>,
}

pub(crate) async fn find_exported_profile_document(
    pool: &PgPool,
    account: IdentityId,
) -> Result<Option<ExportedProfileDocument>, sqlx::Error> {
    let mut connection = pool.acquire().await?;
    let may_hold_removed_content =
        match check_profile_document_resolved(&mut connection, account.as_uuid()).await {
            Ok(()) => false,
            Err(RedactionGuardError::Database(error)) => return Err(error),
            Err(_) => true,
        };
    sqlx::query_as(concat!(
        "SELECT language, visibility, ",
        utc_timestamp!("GREATEST(published_at, visibility_changed_at)"),
        " AS updated_at,
                CASE WHEN NOT $2 THEN document END AS document
         FROM profile_documents
         WHERE identity_id = $1"
    ))
    .bind(account)
    .bind(may_hold_removed_content)
    .fetch_optional(&mut *connection)
    .await
}
