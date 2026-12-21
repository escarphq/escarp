// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    collections::BTreeSet,
    time::{SystemTime, UNIX_EPOCH},
};

use futures_util::{StreamExt, TryStreamExt, stream};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    entry::Entry,
    store::{EntryKind, EntryRef, ListedEntry, RedactionRegister, RegisterError},
};

const MAX_LISTED_IDS: usize = 20;
pub(super) const ENTRY_READ_CONCURRENCY: usize = 8;

#[derive(Debug, thiserror::Error)]
pub enum RegisterCheckError {
    #[error("redaction_register_required: redactions exist but no takedown register is configured")]
    NotConfigured,
    #[error("redaction_register_unavailable: the takedown register cannot be read ({0})")]
    Unreachable(#[source] RegisterError),
    #[error(
        "redaction_register_not_initialized: neither the database nor the register holds an \
         identity. On a new installation run `rhemon_api init-redaction-register \
         [--actor <username>]`. After a restore from a backup do not run it: configure the \
         original takedown register instead, because a new register forgets every earlier \
         removal"
    )]
    NotInitialized,
    #[error(
        "redaction_register_not_adopted: the database predates the register identity; run \
         `rhemon_api reapply-redactions --actor <username>`"
    )]
    NotAdopted,
    #[error(
        "redaction_register_identity_missing: the register holds no identity object; after a \
         restore configure the original takedown register"
    )]
    IdentityMissing,
    #[error(
        "redaction_register_identity_mismatch: the register belongs to another installation; \
         after a restore configure the original takedown register"
    )]
    IdentityMismatch,
    #[error(
        "redaction_register_unknown_entries: {count} register entries are unknown to the \
         database, run `rhemon_api reapply-redactions --actor <username>` (ids: {ids})"
    )]
    UnknownEntries { count: usize, ids: String },
    #[error("redaction_register_unrecognised_object: {0}")]
    UnrecognisedObject(String),
    #[error("redaction_register_corrupt: {0}")]
    Corrupt(#[source] RegisterError),
    #[error(
        "redaction_register_incomplete: {count} written outbox rows have no register object \
         (ids: {ids})"
    )]
    Incomplete { count: usize, ids: String },
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl RegisterCheckError {
    pub fn is_mismatch(&self) -> bool {
        matches!(
            self,
            Self::NotAdopted
                | Self::IdentityMissing
                | Self::IdentityMismatch
                | Self::UnknownEntries { .. }
        )
    }
}

fn list_register(error: RegisterError) -> RegisterCheckError {
    match error {
        RegisterError::UnrecognisedObject(path) => RegisterCheckError::UnrecognisedObject(path),
        error => RegisterCheckError::Unreachable(error),
    }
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
) -> Result<(), RegisterCheckError> {
    let Some(register) = register else {
        return check_without_register(db).await;
    };
    check_identity(db, register).await?;
    let written = read_written_rows(db, register).await?;
    let listed = register.list_entry_details().await.map_err(list_register)?;
    let entries: Vec<EntryRef> = listed.iter().map(|listed| listed.entry).collect();
    let unknown = unknown_among(db, &entries).await?;
    if !unknown.is_empty() {
        let ids: Vec<Uuid> = unknown.iter().map(|entry| entry.id).collect();
        return Err(RegisterCheckError::UnknownEntries {
            count: unknown.len(),
            ids: describe(&ids),
        });
    }
    check_written_rows(&written, &entries)?;
    read_recent_entries(register, &listed).await
}

pub async fn compare_redaction_register(
    db: &PgPool,
    register: &RedactionRegister,
) -> Result<(), RegisterCheckError> {
    check_identity(db, register).await?;
    let listing = register
        .list_entry_listing()
        .await
        .map_err(RegisterCheckError::Unreachable)?;
    let entries: Vec<EntryRef> = listing.entries.iter().map(|listed| listed.entry).collect();
    let unknown = unknown_among(db, &entries).await?;
    if !unknown.is_empty() {
        let ids: Vec<Uuid> = unknown.iter().map(|entry| entry.id).collect();
        return Err(RegisterCheckError::UnknownEntries {
            count: unknown.len(),
            ids: describe(&ids),
        });
    }
    match listing.unrecognised.into_iter().next() {
        Some(path) => Err(RegisterCheckError::UnrecognisedObject(path)),
        None => Ok(()),
    }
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
        (None, None) => Err(RegisterCheckError::NotInitialized),
    }
}

pub(super) async fn unknown_among(
    db: &PgPool,
    entries: &[EntryRef],
) -> Result<Vec<EntryRef>, RegisterCheckError> {
    let mut unknown = Vec::new();
    for kind in EntryKind::ALL {
        let ids: Vec<Uuid> = entries
            .iter()
            .filter(|entry| entry.kind == kind)
            .map(|entry| entry.id)
            .collect();
        for batch in ids.chunks(1000) {
            let found = match kind {
                EntryKind::Redaction => unknown_redactions(db, batch).await?,
                EntryKind::MediaRemoval => unknown_media_removals(db, batch).await?,
                EntryKind::CommentRemoval => unknown_comment_removals(db, batch).await?,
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

async fn unknown_comment_removals(db: &PgPool, ids: &[Uuid]) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT candidate FROM unnest($1::uuid[]) AS candidate
         WHERE NOT EXISTS (
             SELECT 1 FROM comment_removal_events WHERE comment_removal_events.id = candidate)
         ORDER BY candidate",
    )
    .bind(ids)
    .fetch_all(db)
    .await
}

async fn read_written_rows(
    db: &PgPool,
    register: &RedactionRegister,
) -> Result<Vec<EntryRef>, RegisterCheckError> {
    let written: Vec<(String, Uuid)> = sqlx::query_as(
        "SELECT kind, entry_id FROM redaction_register_outbox
         WHERE written_at IS NOT NULL AND written_at > now() - make_interval(secs => $1)
         ORDER BY entry_id",
    )
    .bind(register.retention().as_secs_f64())
    .fetch_all(db)
    .await?;
    Ok(written
        .into_iter()
        .filter_map(|(kind, id)| {
            Some(EntryRef {
                kind: EntryKind::parse(&kind)?,
                id,
            })
        })
        .collect())
}

fn check_written_rows(
    written: &[EntryRef],
    present: &[EntryRef],
) -> Result<(), RegisterCheckError> {
    let present: BTreeSet<&EntryRef> = present.iter().collect();
    let missing: Vec<Uuid> = written
        .iter()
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

async fn read_recent_entries(
    register: &RedactionRegister,
    listed: &[ListedEntry],
) -> Result<(), RegisterCheckError> {
    let cutoff = SystemTime::now()
        .checked_sub(register.retention())
        .unwrap_or(UNIX_EPOCH);
    let recent: Vec<EntryRef> = listed
        .iter()
        .filter(|listed| listed.modified >= cutoff)
        .map(|listed| listed.entry)
        .collect();
    stream::iter(recent)
        .map(|entry| async move {
            let Some(bytes) = register
                .read_entry(entry)
                .await
                .map_err(RegisterCheckError::Unreachable)?
            else {
                return Ok(());
            };
            Entry::parse(entry, &bytes)
                .map(|_| ())
                .map_err(RegisterCheckError::Corrupt)
        })
        .buffer_unordered(ENTRY_READ_CONCURRENCY)
        .try_collect::<()>()
        .await
}
