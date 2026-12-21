// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{accounts::IdentityId, redactions::models::Category};

#[derive(sqlx::FromRow)]
pub(super) struct StoredDocument {
    pub(super) revision_id: Uuid,
    pub(super) visibility: String,
    pub(super) document_bytes: i32,
    pub(super) publication: String,
}

pub(super) struct NewProfileRedaction<'a> {
    pub(super) id: Uuid,
    pub(super) actor: Uuid,
    pub(super) category: Category,
    pub(super) case_reference: &'a str,
    pub(super) identity: IdentityId,
    pub(super) targets: &'a Value,
    pub(super) affected: &'a Value,
}

pub(super) async fn find_identity_by_username(
    connection: &mut PgConnection,
    username: &str,
) -> Result<Option<IdentityId>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT identities.id
         FROM identities
         JOIN profiles ON profiles.identity_id = identities.id
         WHERE identities.username = $1",
    )
    .bind(username)
    .fetch_optional(connection)
    .await
}

pub(super) async fn lock_profile(
    connection: &mut PgConnection,
    identity: IdentityId,
) -> Result<bool, sqlx::Error> {
    let found: Option<i64> =
        sqlx::query_scalar("SELECT version FROM profiles WHERE identity_id = $1 FOR UPDATE")
            .bind(identity)
            .fetch_optional(connection)
            .await?;
    Ok(found.is_some())
}

pub(super) async fn find_document(
    connection: &mut PgConnection,
    identity: IdentityId,
) -> Result<Option<StoredDocument>, sqlx::Error> {
    sqlx::query_as(
        "SELECT revision_id, visibility, document_bytes,
                to_char(published_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')
                    AS publication
         FROM profile_documents WHERE identity_id = $1",
    )
    .bind(identity)
    .fetch_optional(connection)
    .await
}

pub(super) async fn load_document(
    connection: &mut PgConnection,
    identity: IdentityId,
) -> Result<Value, sqlx::Error> {
    sqlx::query_scalar("SELECT document FROM profile_documents WHERE identity_id = $1")
        .bind(identity)
        .fetch_one(connection)
        .await
}

pub(super) async fn insert_redaction(
    connection: &mut PgConnection,
    redaction: &NewProfileRedaction<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO redactions
             (id, actor_id, category, case_reference, subject_type, subject_id, targets, affected,
              created_at)
         VALUES ($1, $2, $3, $4, 'profile', $5, $6, $7,
                 GREATEST(
                     clock_timestamp(),
                     COALESCE(
                         (SELECT max(created_at) + interval '1 microsecond'
                          FROM redactions
                          WHERE subject_type = 'profile' AND subject_id = $5),
                         '-infinity'::timestamptz)
                 ))",
    )
    .bind(redaction.id)
    .bind(redaction.actor)
    .bind(redaction.category.as_str())
    .bind(redaction.case_reference)
    .bind(redaction.identity)
    .bind(redaction.targets)
    .bind(redaction.affected)
    .execute(&mut *connection)
    .await?;
    sqlx::query("SELECT set_config('rhemon.redaction_id', $1, true)")
        .bind(redaction.id.to_string())
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn rotate_document(
    connection: &mut PgConnection,
    identity: IdentityId,
    new_revision: Uuid,
    document: Option<&str>,
    withdraw: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE profile_documents
         SET revision_id = $2,
             document = COALESCE($3::jsonb, document),
             visibility = CASE WHEN $4 THEN 'private' ELSE visibility END
         WHERE identity_id = $1",
    )
    .bind(identity)
    .bind(new_revision)
    .bind(document)
    .bind(withdraw)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn move_draft_base(
    connection: &mut PgConnection,
    identity: IdentityId,
    old_revision: Uuid,
    new_revision: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE profile_drafts SET base_revision_id = $3
         WHERE owner_id = $1 AND base_revision_id = $2",
    )
    .bind(identity)
    .bind(old_revision)
    .bind(new_revision)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn reset_profile(
    connection: &mut PgConnection,
    identity: IdentityId,
    biography: bool,
    display_name: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE profiles
         SET biography = CASE WHEN $2 THEN '' ELSE profiles.biography END,
             display_name = CASE WHEN $3 THEN identities.username ELSE profiles.display_name END,
             version = profiles.version + 1,
             updated_at = now()
         FROM identities
         WHERE profiles.identity_id = $1 AND identities.id = profiles.identity_id",
    )
    .bind(identity)
    .bind(biography)
    .bind(display_name)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn find_open_profile_copies(
    connection: &mut PgConnection,
    excluded: IdentityId,
    retired: &Value,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT profile_documents.identity_id
         FROM profile_documents
         WHERE profile_documents.visibility = 'public'
           AND profile_documents.identity_id <> $3
           AND EXISTS (
               SELECT 1
               FROM regexp_matches(profile_documents.document::text, $2, 'g') AS found (match)
               WHERE $1::jsonb ? found.match[1]
           )
         ORDER BY profile_documents.identity_id",
    )
    .bind(retired)
    .bind(crate::articles::UUID_PATTERN)
    .bind(excluded)
    .fetch_all(connection)
    .await
}
