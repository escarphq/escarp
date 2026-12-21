// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeSet;

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    delivery::{DeliveryError, deliver_due_entries},
    entry::{Entry, build_media_removal_entry, build_redaction_entry},
    replay::ReplayError,
    store::{EntryKind, EntryRef, RedactionRegister, RegisterError},
};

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

pub async fn register_unregistered_media_removals(
    db: &PgPool,
    register: &RedactionRegister,
) -> Result<usize, QueueRemovalsError> {
    let candidates: Vec<Uuid> = sqlx::query_scalar(
        "SELECT media.id FROM media
         WHERE media.status = 'removed'
           AND NOT EXISTS (
               SELECT 1 FROM redaction_register_outbox AS outbox
               WHERE outbox.kind = 'media_removal' AND outbox.entry_id = media.id)
         ORDER BY media.id",
    )
    .fetch_all(db)
    .await?;
    if candidates.is_empty() {
        return Ok(0);
    }
    let registered: BTreeSet<EntryRef> = register.list_entries().await?.into_iter().collect();
    let mut queued = 0;
    for id in candidates {
        let entry = EntryRef {
            kind: EntryKind::MediaRemoval,
            id,
        };
        if registered.contains(&entry) {
            continue;
        }
        let mut connection = db.acquire().await?;
        enqueue_media_removal_entry(&mut connection, id).await?;
        queued += 1;
    }
    while deliver_due_entries(db, register).await? > 0 {}
    Ok(queued)
}
