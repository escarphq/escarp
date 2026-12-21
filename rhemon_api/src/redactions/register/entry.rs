// SPDX-License-Identifier: AGPL-3.0-only

use axum::body::Bytes;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::PgConnection;
use uuid::Uuid;

use super::store::{EntryKind, EntryRef, RegisterError};
use crate::articles::{CommentRemovalEvent, find_comment_removal_event};

const ENTRY_VERSION: u32 = 1;
const TIMESTAMP_FORMAT: &str = "YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum Entry {
    Redaction(RedactionEntry),
    MediaRemoval(MediaRemovalEntry),
    CommentRemoval(CommentRemovalEntry),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Subject {
    #[serde(rename = "type")]
    pub(super) kind: String,
    pub(super) id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct EntryRevision {
    pub(super) revision_id: Uuid,
    pub(super) treatment: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) head_mapping: Option<Map<String, Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct RedactionEntry {
    pub(super) version: u32,
    pub(super) id: Uuid,
    pub(super) created_at: String,
    pub(super) category: String,
    pub(super) case_reference: String,
    pub(super) subject: Subject,
    pub(super) targets: Value,
    pub(super) affected: Value,
    pub(super) revisions: Vec<EntryRevision>,
    pub(super) retired: Vec<Uuid>,
    pub(super) markers: Vec<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct MediaRemovalEntry {
    pub(super) version: u32,
    pub(super) id: Uuid,
    pub(super) removed_at: String,
    pub(super) reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) case_reference: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct CommentRemovalEntry {
    pub(super) version: u32,
    #[serde(flatten)]
    pub(super) event: CommentRemovalEvent,
}

impl Entry {
    pub(super) fn reference(&self) -> EntryRef {
        match self {
            Self::Redaction(entry) => EntryRef {
                kind: EntryKind::Redaction,
                id: entry.id,
            },
            Self::MediaRemoval(entry) => EntryRef {
                kind: EntryKind::MediaRemoval,
                id: entry.id,
            },
            Self::CommentRemoval(entry) => EntryRef {
                kind: EntryKind::CommentRemoval,
                id: entry.event.id,
            },
        }
    }

    pub(super) fn occurred_at(&self) -> &str {
        match self {
            Self::Redaction(entry) => &entry.created_at,
            Self::MediaRemoval(entry) => &entry.removed_at,
            Self::CommentRemoval(entry) => &entry.event.occurred_at,
        }
    }

    pub(super) fn parse(expected: EntryRef, bytes: &Bytes) -> Result<Self, RegisterError> {
        let malformed = || RegisterError::Malformed(expected.id);
        let entry: Self = serde_json::from_slice(bytes).map_err(|_| malformed())?;
        let (version, is_consistent) = match &entry {
            Self::Redaction(entry) => (entry.version, true),
            Self::MediaRemoval(entry) => (entry.version, true),
            Self::CommentRemoval(entry) => (entry.version, entry.event.is_consistent()),
        };
        if entry.reference() != expected || version != ENTRY_VERSION || !is_consistent {
            return Err(malformed());
        }
        Ok(entry)
    }

    pub(super) fn to_bytes(&self) -> Result<Bytes, serde_json::Error> {
        serde_json::to_vec(self).map(Bytes::from)
    }
}

#[derive(sqlx::FromRow)]
struct RedactionRow {
    created_at: String,
    category: String,
    case_reference: String,
    subject_type: String,
    subject_id: Uuid,
    targets: Value,
    affected: Value,
}

#[derive(sqlx::FromRow)]
struct RevisionRow {
    revision_id: Uuid,
    treatment: String,
    head_mapping: Option<Value>,
}

pub(super) async fn build_redaction_entry(
    connection: &mut PgConnection,
    id: Uuid,
) -> Result<Option<Entry>, sqlx::Error> {
    let query = format!(
        "SELECT to_char(created_at AT TIME ZONE 'UTC', '{TIMESTAMP_FORMAT}') AS created_at,
                category, case_reference, subject_type, subject_id, targets, affected
         FROM redactions WHERE id = $1 AND replay_of IS NULL"
    );
    let row: Option<RedactionRow> = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(id)
        .fetch_optional(&mut *connection)
        .await?;
    let Some(row) = row else { return Ok(None) };
    let revisions: Vec<RevisionRow> = sqlx::query_as(
        "SELECT revision_id, treatment, head_mapping
         FROM redaction_revisions WHERE redaction_id = $1 ORDER BY revision_id",
    )
    .bind(id)
    .fetch_all(&mut *connection)
    .await?;
    let retired: Vec<Uuid> = sqlx::query_scalar(
        "SELECT element_id FROM redacted_elements WHERE redaction_id = $1 ORDER BY element_id",
    )
    .bind(id)
    .fetch_all(&mut *connection)
    .await?;
    let markers: Vec<Uuid> = sqlx::query_scalar(
        "SELECT element_id FROM redaction_markers WHERE redaction_id = $1 ORDER BY element_id",
    )
    .bind(id)
    .fetch_all(&mut *connection)
    .await?;
    Ok(Some(Entry::Redaction(RedactionEntry {
        version: ENTRY_VERSION,
        id,
        created_at: row.created_at,
        category: row.category,
        case_reference: row.case_reference,
        subject: Subject {
            kind: row.subject_type,
            id: row.subject_id,
        },
        targets: row.targets,
        affected: row.affected,
        revisions: revisions
            .into_iter()
            .map(|revision| EntryRevision {
                revision_id: revision.revision_id,
                treatment: revision.treatment,
                head_mapping: match revision.head_mapping {
                    Some(Value::Object(mapping)) => Some(mapping),
                    _ => None,
                },
            })
            .collect(),
        retired,
        markers,
    })))
}

#[derive(sqlx::FromRow)]
struct MediaRow {
    removed_at: String,
    removal_reason: String,
}

pub(super) async fn build_media_removal_entry(
    connection: &mut PgConnection,
    id: Uuid,
) -> Result<Option<Entry>, sqlx::Error> {
    let query = format!(
        "SELECT to_char(removed_at AT TIME ZONE 'UTC', '{TIMESTAMP_FORMAT}') AS removed_at,
                removal_reason
         FROM media WHERE id = $1 AND status = 'removed'"
    );
    let row: Option<MediaRow> = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(id)
        .fetch_optional(&mut *connection)
        .await?;
    let Some(row) = row else { return Ok(None) };
    let case_reference: Option<String> = sqlx::query_scalar(
        "SELECT case_reference FROM redactions
         WHERE jsonb_typeof(affected -> 'media') = 'array' AND (affected -> 'media') ? $1
         ORDER BY created_at, id LIMIT 1",
    )
    .bind(id.to_string())
    .fetch_optional(&mut *connection)
    .await?;
    Ok(Some(Entry::MediaRemoval(MediaRemovalEntry {
        version: ENTRY_VERSION,
        id,
        removed_at: row.removed_at,
        reason: row.removal_reason,
        case_reference,
    })))
}

pub(super) async fn build_comment_removal_entry(
    connection: &mut PgConnection,
    id: Uuid,
) -> Result<Option<Entry>, sqlx::Error> {
    let event = find_comment_removal_event(connection, id).await?;
    Ok(event.map(|event| {
        Entry::CommentRemoval(CommentRemovalEntry {
            version: ENTRY_VERSION,
            event,
        })
    }))
}
