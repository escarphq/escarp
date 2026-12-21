// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::store::{EntryKind, EntryRef, RedactionRegister, RegisterError};

const MAX_LISTED_IDS: usize = 20;

#[derive(Debug, thiserror::Error)]
pub enum RegisterCheckError {
    #[error("redaction_register_required: redactions exist but no takedown register is configured")]
    NotConfigured,
    #[error("redaction_register_unavailable: the takedown register cannot be read ({0})")]
    Unreachable(#[source] RegisterError),
    #[error(
        "redaction_register_not_initialized: run `rhemon_api init-redaction-register \
         [--actor <username>]` before the first start"
    )]
    NotInitialized,
    #[error(
        "redaction_register_not_adopted: the database predates the register identity; run \
         `rhemon_api reapply-redactions [--actor <username>]`"
    )]
    NotAdopted,
    #[error("redaction_register_identity_missing: the register holds no identity object")]
    IdentityMissing,
    #[error("redaction_register_identity_mismatch: the register belongs to another installation")]
    IdentityMismatch,
    #[error(
        "redaction_register_unknown_entries: {count} register entries are unknown to the \
         database, run `rhemon_api reapply-redactions [--actor <username>]` (ids: {ids})"
    )]
    UnknownEntries { count: usize, ids: String },
    #[error(
        "redaction_register_incomplete: {count} written outbox rows have no register object \
         (ids: {ids})"
    )]
    Incomplete { count: usize, ids: String },
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

fn describe(ids: &[Uuid]) -> String {
    let mut listed: Vec<String> = ids
        .iter()
        .take(MAX_LISTED_IDS)
        .map(ToString::to_string)
        .collect();
    if ids.len() > MAX_LISTED_IDS {
        listed.push("...".to_owned());
    }
    listed.join(", ")
}

pub(super) async fn read_database_identity(
    connection: &mut PgConnection,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar("SELECT register_id FROM redaction_register_identity")
        .fetch_optional(connection)
        .await
}

pub async fn check_redaction_register(
    db: &PgPool,
    register: Option<&RedactionRegister>,
    local_development: bool,
) -> Result<(), RegisterCheckError> {
    let Some(register) = register else {
        return check_without_register(db).await;
    };
    check_identity(db, register, local_development).await?;
    let unknown = find_unknown_entries(db, register).await?;
    if !unknown.is_empty() {
        let ids: Vec<Uuid> = unknown.iter().map(|entry| entry.id).collect();
        return Err(RegisterCheckError::UnknownEntries {
            count: unknown.len(),
            ids: describe(&ids),
        });
    }
    check_written_rows(db, register).await
}

async fn check_without_register(db: &PgPool) -> Result<(), RegisterCheckError> {
    let holds_rows: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM redactions)
             OR EXISTS (SELECT 1 FROM redaction_register_outbox)
             OR EXISTS (SELECT 1 FROM redaction_register_identity)",
    )
    .fetch_one(db)
    .await?;
    if holds_rows {
        return Err(RegisterCheckError::NotConfigured);
    }
    Ok(())
}

async fn check_identity(
    db: &PgPool,
    register: &RedactionRegister,
    local_development: bool,
) -> Result<(), RegisterCheckError> {
    let mut connection = db.acquire().await?;
    let stored = read_database_identity(&mut connection).await?;
    let published = register
        .read_identity()
        .await
        .map_err(RegisterCheckError::Unreachable)?;
    match (stored, published) {
        (Some(stored), Some(published)) if stored == published => Ok(()),
        (Some(_), Some(_)) => Err(RegisterCheckError::IdentityMismatch),
        (Some(_), None) => Err(RegisterCheckError::IdentityMissing),
        (None, Some(_)) => Err(RegisterCheckError::NotAdopted),
        (None, None) if local_development => Ok(()),
        (None, None) => Err(RegisterCheckError::NotInitialized),
    }
}

pub(super) async fn find_unknown_entries(
    db: &PgPool,
    register: &RedactionRegister,
) -> Result<Vec<EntryRef>, RegisterCheckError> {
    let entries = register
        .list_entries()
        .await
        .map_err(RegisterCheckError::Unreachable)?;
    let mut unknown = Vec::new();
    for kind in [EntryKind::Redaction, EntryKind::MediaRemoval] {
        let ids: Vec<Uuid> = entries
            .iter()
            .filter(|entry| entry.kind == kind)
            .map(|entry| entry.id)
            .collect();
        for batch in ids.chunks(1000) {
            let found = match kind {
                EntryKind::Redaction => unknown_redactions(db, batch).await?,
                EntryKind::MediaRemoval => unknown_media_removals(db, batch).await?,
            };
            unknown.extend(found.into_iter().map(|id| EntryRef { kind, id }));
        }
    }
    unknown.sort_unstable();
    Ok(unknown)
}

async fn unknown_redactions(db: &PgPool, ids: &[Uuid]) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT candidate FROM unnest($1::uuid[]) AS candidate
         WHERE NOT EXISTS (
             SELECT 1 FROM redactions
             WHERE redactions.id = candidate OR redactions.replay_of = candidate)
         ORDER BY candidate",
    )
    .bind(ids)
    .fetch_all(db)
    .await
}

async fn unknown_media_removals(db: &PgPool, ids: &[Uuid]) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT candidate FROM unnest($1::uuid[]) AS candidate
         WHERE EXISTS (
             SELECT 1 FROM media WHERE media.id = candidate AND media.status <> 'removed')
         ORDER BY candidate",
    )
    .bind(ids)
    .fetch_all(db)
    .await
}

async fn check_written_rows(
    db: &PgPool,
    register: &RedactionRegister,
) -> Result<(), RegisterCheckError> {
    let present: BTreeSet<EntryRef> = register
        .list_entries()
        .await
        .map_err(RegisterCheckError::Unreachable)?
        .into_iter()
        .collect();
    let written: Vec<(String, Uuid)> = sqlx::query_as(
        "SELECT kind, entry_id FROM redaction_register_outbox
         WHERE written_at IS NOT NULL AND written_at > now() - make_interval(secs => $1)
         ORDER BY entry_id",
    )
    .bind(register.retention().as_secs_f64())
    .fetch_all(db)
    .await?;
    let missing: Vec<Uuid> = written
        .into_iter()
        .filter_map(|(kind, id)| {
            Some(EntryRef {
                kind: EntryKind::parse(&kind)?,
                id,
            })
        })
        .filter(|entry| !present.contains(entry))
        .map(|entry| entry.id)
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(RegisterCheckError::Incomplete {
        count: missing.len(),
        ids: describe(&missing),
    })
}
