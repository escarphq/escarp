// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    delivery::{DeliveryError, deliver_due_entries},
    entry::{Entry, build_comment_removal_entry, build_media_removal_entry, build_redaction_entry},
    replay::ReplayError,
    store::{EntryKind, EntryRef, RedactionRegister, RegisterError},
};
use crate::queues::{AFTER_REPEATED_FAILURES, QueueBacklog, queue_backlog_columns};

fn encode(entry: Option<Entry>, id: Uuid) -> Result<Vec<u8>, sqlx::Error> {
    let entry = entry
        .ok_or_else(|| sqlx::Error::Protocol(format!("register entry {id} has no source row")))?;
    entry
        .to_bytes()
        .map(|bytes| bytes.to_vec())
        .map_err(|error| sqlx::Error::Encode(Box::new(error)))
}

pub(crate) async fn enqueue_redaction_entry(
    connection: &mut PgConnection,
    id: Uuid,
) -> Result<(), sqlx::Error> {
    let entry = build_redaction_entry(connection, id).await?;
    let body = encode(entry, id)?;
    sqlx::query(
        "INSERT INTO redaction_register_outbox (entry_id, kind, body)
         VALUES ($1, 'redaction', $2)",
    )
    .bind(id)
    .bind(body)
    .execute(connection)
    .await?;
    Ok(())
}

pub(crate) async fn enqueue_media_removal_entry(
    connection: &mut PgConnection,
    id: Uuid,
) -> Result<(), sqlx::Error> {
    let entry = build_media_removal_entry(connection, id).await?;
    let body = encode(entry, id)?;
    sqlx::query(
        "INSERT INTO redaction_register_outbox (entry_id, kind, body)
         VALUES ($1, 'media_removal', $2)
         ON CONFLICT (kind, entry_id)
         DO UPDATE SET body = COALESCE(redaction_register_outbox.body, EXCLUDED.body)",
    )
    .bind(id)
    .bind(body)
    .execute(connection)
    .await?;
    Ok(())
}

pub(crate) async fn enqueue_comment_removal_entry(
    connection: &mut PgConnection,
    id: Uuid,
) -> Result<(), sqlx::Error> {
    let entry = build_comment_removal_entry(connection, id).await?;
    let body = encode(entry, id)?;
    sqlx::query(
        "INSERT INTO redaction_register_outbox (entry_id, kind, body)
         VALUES ($1, 'comment_removal', $2)
         ON CONFLICT (kind, entry_id) DO NOTHING",
    )
    .bind(id)
    .bind(body)
    .execute(connection)
    .await?;
    Ok(())
}

#[derive(Debug, thiserror::Error)]
pub enum QueueRemovalsError {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Register(#[from] RegisterError),
}

impl From<DeliveryError> for QueueRemovalsError {
    fn from(error: DeliveryError) -> Self {
        let DeliveryError::Database(error) = error;
        Self::Database(error)
    }
}

impl From<QueueRemovalsError> for ReplayError {
    fn from(error: QueueRemovalsError) -> Self {
        match error {
            QueueRemovalsError::Database(error) => Self::Database(error),
            QueueRemovalsError::Register(error) => Self::Register(error),
        }
    }
}

pub(super) async fn find_unqueued_removals(
    connection: &mut PgConnection,
) -> Result<Vec<EntryRef>, sqlx::Error> {
    let media: Vec<Uuid> = sqlx::query_scalar(
        "SELECT media.id FROM media
         WHERE media.status = 'removed'
           AND NOT EXISTS (
               SELECT 1 FROM redaction_register_outbox AS outbox
               WHERE outbox.kind = 'media_removal' AND outbox.entry_id = media.id)
         ORDER BY media.id",
    )
    .fetch_all(&mut *connection)
    .await?;
    let comments: Vec<Uuid> = sqlx::query_scalar(
        "SELECT events.id FROM comment_removal_events AS events
         WHERE NOT EXISTS (
             SELECT 1 FROM redaction_register_outbox AS outbox
             WHERE outbox.kind = 'comment_removal' AND outbox.entry_id = events.id)
         ORDER BY events.id",
    )
    .fetch_all(connection)
    .await?;
    let refer = |kind| move |id| EntryRef { kind, id };
    Ok(media
        .into_iter()
        .map(refer(EntryKind::MediaRemoval))
        .chain(comments.into_iter().map(refer(EntryKind::CommentRemoval)))
        .collect())
}

pub(super) async fn enqueue_entry(
    connection: &mut PgConnection,
    entry: EntryRef,
) -> Result<(), sqlx::Error> {
    match entry.kind {
        EntryKind::Redaction => enqueue_redaction_entry(connection, entry.id).await,
        EntryKind::MediaRemoval => enqueue_media_removal_entry(connection, entry.id).await,
        EntryKind::CommentRemoval => enqueue_comment_removal_entry(connection, entry.id).await,
    }
}

pub async fn register_unregistered_removals(
    db: &PgPool,
    register: &RedactionRegister,
) -> Result<usize, QueueRemovalsError> {
    let candidates = find_unqueued_removals(&mut *db.acquire().await?).await?;
    if candidates.is_empty() {
        return Ok(0);
    }
    let registered: BTreeSet<EntryRef> = register.list_entries().await?.into_iter().collect();
    let mut queued = 0;
    for entry in candidates {
        if registered.contains(&entry) {
            continue;
        }
        let mut connection = db.acquire().await?;
        enqueue_entry(&mut connection, entry).await?;
        queued += 1;
    }
    while deliver_due_entries(db, register).await? > 0 {}
    Ok(queued)
}

pub(crate) async fn register_backlog(db: &PgPool) -> Result<QueueBacklog, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        queue_backlog_columns!("available_at"),
        " FROM redaction_register_outbox
         WHERE written_at IS NULL"
    ))
    .bind(AFTER_REPEATED_FAILURES)
    .fetch_one(db)
    .await
}

pub(crate) async fn has_outstanding_entries(db: &PgPool) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM redaction_outstanding)")
        .fetch_one(db)
        .await
}
