// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::Value;
use sqlx::{PgConnection, PgPool, Postgres, QueryBuilder};
use uuid::Uuid;

use super::{
    filter::{ActionFilter, ActorFilter, AuditFilter},
    models::{AuditActor, AuditEntry, AuditEvent, AuditTarget},
};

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
    filter: &AuditFilter,
    before: Option<Uuid>,
    limit: i64,
) -> Result<Vec<AuditEntry>, sqlx::Error> {
    let mut query = QueryBuilder::new(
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
         WHERE true",
    );
    if let Some(before) = before {
        query.push(" AND entries.id < ").push_bind(before);
    }
    push_filter(&mut query, filter);
    query
        .push(" ORDER BY entries.id DESC LIMIT ")
        .push_bind(limit);
    let rows: Vec<AuditEntryRow> = query.build_query_as().fetch_all(pool).await?;
    Ok(rows.into_iter().map(AuditEntry::from).collect())
}

fn push_filter(query: &mut QueryBuilder<Postgres>, filter: &AuditFilter) {
    match &filter.actor {
        Some(ActorFilter::Id(id)) => {
            query.push(" AND entries.actor_id = ").push_bind(id);
        }
        Some(ActorFilter::Username(username)) => {
            query
                .push(" AND entries.actor_id = (SELECT id FROM identities WHERE username = ")
                .push_bind(username.as_str())
                .push(")");
        }
        None => {}
    }
    match &filter.action {
        Some(ActionFilter::Exact(action)) => {
            query.push(" AND entries.action = ").push_bind(action);
        }
        Some(ActionFilter::Domain(domain)) => {
            query
                .push(" AND split_part(entries.action, '.', 1) = ")
                .push_bind(domain);
        }
        None => {}
    }
    if let Some(target_type) = &filter.target_type {
        query
            .push(" AND entries.target_type = ")
            .push_bind(target_type.as_str());
    }
    if let Some(target_id) = filter.target_id {
        query.push(" AND entries.target_id = ").push_bind(target_id);
    }
    if let Some(from) = &filter.from {
        query
            .push(" AND entries.occurred_at >= ")
            .push_bind(from.as_str())
            .push("::text::timestamptz");
    }
    if let Some(until) = &filter.until {
        query
            .push(" AND entries.occurred_at < ")
            .push_bind(until.as_str())
            .push("::text::timestamptz");
    }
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
