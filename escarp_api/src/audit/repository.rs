// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::Value;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::models::{AuditActor, AuditEntry, AuditEvent, AuditTarget};

pub(crate) async fn record_audit_event(
    connection: &mut PgConnection,
    event: AuditEvent,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO audit_log_entries (id, actor_id, action, target_type, target_id, details)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(Uuid::now_v7())
    .bind(event.actor)
    .bind(event.action)
    .bind(event.target_type)
    .bind(event.target_id)
    .bind(event.details)
    .execute(connection)
    .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct AuditEntryRow {
    id: Uuid,
    occurred_at: String,
    action: String,
    actor_id: Option<Uuid>,
    actor_username: Option<String>,
    target_type: String,
    target_id: Uuid,
    target_username: Option<String>,
    details: Value,
}

pub(crate) async fn list_audit_entries(
    pool: &PgPool,
    before: Option<Uuid>,
    limit: i64,
) -> Result<Vec<AuditEntry>, sqlx::Error> {
    let rows: Vec<AuditEntryRow> = sqlx::query_as(
        "SELECT entries.id,
                to_char(entries.occurred_at AT TIME ZONE 'UTC',
                        'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS occurred_at,
                entries.action,
                entries.actor_id,
                actors.username AS actor_username,
                entries.target_type,
                entries.target_id,
                targets.username AS target_username,
                entries.details
         FROM audit_log_entries AS entries
         LEFT JOIN identities AS actors ON actors.id = entries.actor_id
         LEFT JOIN identities AS targets
             ON entries.target_type = 'identity' AND targets.id = entries.target_id
         WHERE $1::uuid IS NULL OR entries.id < $1
         ORDER BY entries.id DESC
         LIMIT $2",
    )
    .bind(before)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(AuditEntry::from).collect())
}

impl From<AuditEntryRow> for AuditEntry {
    fn from(row: AuditEntryRow) -> Self {
        Self {
            id: row.id,
            occurred_at: row.occurred_at,
            action: row.action,
            actor: row.actor_id.map(|id| AuditActor {
                id,
                username: row.actor_username,
            }),
            target: AuditTarget {
                target_type: row.target_type,
                id: row.target_id,
                username: row.target_username,
            },
            details: row.details,
        }
    }
}
