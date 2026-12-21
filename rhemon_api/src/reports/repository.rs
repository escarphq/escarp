// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::Value;
use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use super::models::{
    AssigneeFilter, CaseFilter, CaseStatus, CaseView, EventView, ReportCategory, ReportTarget,
    ReportTargetType, Urgency,
};

macro_rules! timestamp {
    ($column:literal) => {
        concat!(
            "to_char(",
            $column,
            " AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')"
        )
    };
}

macro_rules! case_columns {
    () => {
        concat!(
            "cases.id, cases.case_reference, cases.category, cases.status, cases.urgency, ",
            "cases.decision, cases.target_type, cases.target_id, cases.assigned_to, ",
            "'{\"accounts\": [], \"comments\": []}'::jsonb || cases.affected AS affected, ",
            "assignees.username AS assigned_username, ",
            timestamp!("cases.received_at"),
            " AS received_at, ",
            timestamp!("cases.acknowledged_at"),
            " AS acknowledged_at, ",
            timestamp!("cases.assessed_at"),
            " AS assessed_at, ",
            timestamp!("cases.decided_at"),
            " AS decided_at, ",
            timestamp!("cases.closed_at"),
            " AS closed_at, ",
            timestamp!("cases.case_file_deleted_at"),
            " AS case_file_deleted_at"
        )
    };
}

#[derive(sqlx::FromRow)]
struct CaseRow {
    id: Uuid,
    case_reference: String,
    category: String,
    target_type: Option<String>,
    target_id: Option<Uuid>,
    status: String,
    urgency: Option<String>,
    decision: Option<String>,
    affected: Value,
    assigned_to: Option<Uuid>,
    assigned_username: Option<String>,
    received_at: String,
    acknowledged_at: Option<String>,
    assessed_at: Option<String>,
    decided_at: Option<String>,
    closed_at: Option<String>,
    case_file_deleted_at: Option<String>,
}

impl From<CaseRow> for CaseView {
    fn from(row: CaseRow) -> Self {
        Self {
            id: row.id,
            case_reference: row.case_reference,
            category: row.category,
            target: row
                .target_type
                .as_deref()
                .and_then(ReportTargetType::parse)
                .zip(row.target_id)
                .map(|(target_type, id)| ReportTarget { target_type, id }),
            status: row.status,
            urgency: row.urgency,
            decision: row.decision,
            affected: row.affected,
            assigned_to: row.assigned_to,
            assigned_username: row.assigned_username,
            received_at: row.received_at,
            acknowledged_at: row.acknowledged_at,
            assessed_at: row.assessed_at,
            decided_at: row.decided_at,
            closed_at: row.closed_at,
            case_file_deleted_at: row.case_file_deleted_at,
        }
    }
}

#[derive(sqlx::FromRow)]
pub(super) struct SealedCaseFile {
    pub(super) target_url: Vec<u8>,
    pub(super) description: Vec<u8>,
    pub(super) contact_email: Vec<u8>,
    pub(super) reported_comment: Option<Vec<u8>>,
}

pub(super) struct NewEvent<'a> {
    pub(super) id: Uuid,
    pub(super) case_id: Uuid,
    pub(super) kind: &'a str,
    pub(super) actor_id: Option<Uuid>,
    pub(super) status_after: &'a str,
    pub(super) urgency: Option<&'a str>,
    pub(super) decision: Option<&'a str>,
    pub(super) assigned_to: Option<Uuid>,
    pub(super) has_note: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stamp {
    Keep,
    Set,
    SetIfMissing,
    Clear,
}

impl Stamp {
    fn as_str(self) -> &'static str {
        match self {
            Self::Keep => "keep",
            Self::Set => "set",
            Self::SetIfMissing => "set_if_missing",
            Self::Clear => "clear",
        }
    }
}

pub(super) struct CaseChange {
    pub(super) status: String,
    pub(super) urgency: Option<String>,
    pub(super) decision: Option<String>,
    pub(super) affected: Value,
    pub(super) assigned_to: Option<Uuid>,
    pub(super) acknowledged_at: Stamp,
    pub(super) assessed_at: Stamp,
    pub(super) decided_at: Stamp,
    pub(super) closed_at: Stamp,
}

#[derive(sqlx::FromRow)]
pub(super) struct LockedCase {
    pub(super) id: Uuid,
    pub(super) status: String,
    pub(super) urgency: Option<String>,
    pub(super) decision: Option<String>,
    pub(super) affected: Value,
    pub(super) assigned_to: Option<Uuid>,
    pub(super) case_file_deleted: bool,
}

pub(super) async fn next_case_number(
    connection: &mut PgConnection,
) -> Result<(i32, i32), sqlx::Error> {
    sqlx::query_as(
        "INSERT INTO report_case_counters (year, last_number)
         VALUES (EXTRACT(YEAR FROM now() AT TIME ZONE 'UTC')::integer, 1)
         ON CONFLICT (year)
         DO UPDATE SET last_number = report_case_counters.last_number + 1
         RETURNING year, last_number",
    )
    .fetch_one(connection)
    .await
}

pub(super) async fn insert_case(
    connection: &mut PgConnection,
    id: Uuid,
    case_reference: &str,
    category: ReportCategory,
    target: Option<ReportTarget>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO report_cases (id, case_reference, category, target_type, target_id)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(case_reference)
    .bind(category.as_str())
    .bind(target.map(|target| target.target_type.as_str()))
    .bind(target.map(|target| target.id))
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn insert_case_file(
    connection: &mut PgConnection,
    case_id: Uuid,
    file: &SealedCaseFile,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO report_case_files
             (case_id, target_url, description, contact_email, reported_comment)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(case_id)
    .bind(&file.target_url)
    .bind(&file.description)
    .bind(&file.contact_email)
    .bind(&file.reported_comment)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn insert_event(
    connection: &mut PgConnection,
    event: &NewEvent<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO report_case_events
             (id, case_id, kind, actor_id, status_after, urgency, decision, assigned_to, has_note)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(event.id)
    .bind(event.case_id)
    .bind(event.kind)
    .bind(event.actor_id)
    .bind(event.status_after)
    .bind(event.urgency)
    .bind(event.decision)
    .bind(event.assigned_to)
    .bind(event.has_note)
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn insert_note(
    connection: &mut PgConnection,
    event_id: Uuid,
    case_id: Uuid,
    note: &[u8],
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO report_case_notes (event_id, case_id, note) VALUES ($1, $2, $3)")
        .bind(event_id)
        .bind(case_id)
        .bind(note)
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn list_cases(
    executor: impl PgExecutor<'_>,
    filter: &CaseFilter,
    before: Option<Uuid>,
    limit: i64,
) -> Result<Vec<CaseView>, sqlx::Error> {
    let (assignee_id, assignee_username) = match &filter.assignee {
        Some(AssigneeFilter::Identity(id)) => (Some(id.as_uuid()), None),
        Some(AssigneeFilter::Username(username)) => (None, Some(username.as_str())),
        Some(AssigneeFilter::Unassigned) | None => (None, None),
    };
    let rows: Vec<CaseRow> = sqlx::query_as(concat!(
        "SELECT ",
        case_columns!(),
        " FROM report_cases AS cases
         LEFT JOIN identities AS assignees ON assignees.id = cases.assigned_to
         WHERE ($1::text IS NULL OR cases.status = $1)
           AND ($2::text IS NULL OR cases.category = $2)
           AND ($3::text IS NULL OR cases.urgency = $3)
           AND ($4::text IS NULL OR cases.target_type = $4)
           AND ($5::uuid IS NULL OR cases.assigned_to = $5)
           AND ($6::text IS NULL OR assignees.username = $6)
           AND (NOT $7 OR cases.assigned_to IS NULL)
           AND ($8::uuid IS NULL OR cases.id < $8)
         ORDER BY cases.id DESC
         LIMIT $9"
    ))
    .bind(filter.status.map(CaseStatus::as_str))
    .bind(filter.category.map(ReportCategory::as_str))
    .bind(filter.urgency.map(Urgency::as_str))
    .bind(filter.target_type.map(ReportTargetType::as_str))
    .bind(assignee_id)
    .bind(assignee_username)
    .bind(filter.assignee == Some(AssigneeFilter::Unassigned))
    .bind(before)
    .bind(limit)
    .fetch_all(executor)
    .await?;
    Ok(rows.into_iter().map(CaseView::from).collect())
}

pub(super) async fn find_case(
    executor: impl PgExecutor<'_>,
    case_reference: &str,
) -> Result<Option<CaseView>, sqlx::Error> {
    let row: Option<CaseRow> = sqlx::query_as(concat!(
        "SELECT ",
        case_columns!(),
        " FROM report_cases AS cases
         LEFT JOIN identities AS assignees ON assignees.id = cases.assigned_to
         WHERE cases.case_reference = $1"
    ))
    .bind(case_reference)
    .fetch_optional(executor)
    .await?;
    Ok(row.map(CaseView::from))
}

pub(super) async fn lock_case(
    connection: &mut PgConnection,
    case_reference: &str,
) -> Result<Option<LockedCase>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, status, urgency, decision, affected, assigned_to,
                case_file_deleted_at IS NOT NULL AS case_file_deleted
         FROM report_cases
         WHERE case_reference = $1
         FOR UPDATE",
    )
    .bind(case_reference)
    .fetch_optional(connection)
    .await
}

pub(super) async fn find_case_file(
    connection: &mut PgConnection,
    case_id: Uuid,
) -> Result<Option<SealedCaseFile>, sqlx::Error> {
    sqlx::query_as(
        "SELECT target_url, description, contact_email, reported_comment
         FROM report_case_files
         WHERE case_id = $1",
    )
    .bind(case_id)
    .fetch_optional(connection)
    .await
}

pub(super) struct SealedEvent {
    pub(super) view: EventView,
    pub(super) sealed_note: Option<Vec<u8>>,
}

#[derive(sqlx::FromRow)]
struct EventRow {
    id: Uuid,
    kind: String,
    actor_id: Option<Uuid>,
    actor_username: Option<String>,
    status_after: String,
    urgency: Option<String>,
    decision: Option<String>,
    assigned_to: Option<Uuid>,
    has_note: bool,
    sealed_note: Option<Vec<u8>>,
    created_at: String,
}

pub(super) async fn list_events(
    connection: &mut PgConnection,
    case_id: Uuid,
) -> Result<Vec<SealedEvent>, sqlx::Error> {
    let rows: Vec<EventRow> = sqlx::query_as(concat!(
        "SELECT events.id, events.kind, events.actor_id,
                actors.username AS actor_username,
                events.status_after, events.urgency, events.decision, events.assigned_to,
                events.has_note, notes.note AS sealed_note, ",
        timestamp!("events.created_at"),
        " AS created_at
         FROM report_case_events AS events
         LEFT JOIN identities AS actors ON actors.id = events.actor_id
         LEFT JOIN report_case_notes AS notes ON notes.event_id = events.id
         WHERE events.case_id = $1
         ORDER BY events.id"
    ))
    .bind(case_id)
    .fetch_all(connection)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| SealedEvent {
            sealed_note: row.sealed_note,
            view: EventView {
                id: row.id,
                kind: row.kind,
                actor_id: row.actor_id,
                actor_username: row.actor_username,
                status_after: row.status_after,
                urgency: row.urgency,
                decision: row.decision,
                assigned_to: row.assigned_to,
                has_note: row.has_note,
                note: None,
                created_at: row.created_at,
            },
        })
        .collect())
}

pub(super) async fn update_case(
    connection: &mut PgConnection,
    case_id: Uuid,
    change: &CaseChange,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE report_cases SET
             status = $2, urgency = $3, decision = $4, affected = $5, assigned_to = $6,
             acknowledged_at = CASE $7 WHEN 'set' THEN now()
                 WHEN 'set_if_missing' THEN COALESCE(acknowledged_at, now())
                 WHEN 'clear' THEN NULL ELSE acknowledged_at END,
             assessed_at = CASE $8 WHEN 'set' THEN now()
                 WHEN 'set_if_missing' THEN COALESCE(assessed_at, now())
                 WHEN 'clear' THEN NULL ELSE assessed_at END,
             decided_at = CASE $9 WHEN 'set' THEN now()
                 WHEN 'set_if_missing' THEN COALESCE(decided_at, now())
                 WHEN 'clear' THEN NULL ELSE decided_at END,
             closed_at = CASE $10 WHEN 'set' THEN now()
                 WHEN 'set_if_missing' THEN COALESCE(closed_at, now())
                 WHEN 'clear' THEN NULL ELSE closed_at END
         WHERE id = $1",
    )
    .bind(case_id)
    .bind(&change.status)
    .bind(&change.urgency)
    .bind(&change.decision)
    .bind(&change.affected)
    .bind(change.assigned_to)
    .bind(change.acknowledged_at.as_str())
    .bind(change.assessed_at.as_str())
    .bind(change.decided_at.as_str())
    .bind(change.closed_at.as_str())
    .execute(connection)
    .await?;
    Ok(())
}

pub(super) async fn erase_case_file(
    connection: &mut PgConnection,
    case_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM report_case_notes WHERE case_id = $1")
        .bind(case_id)
        .execute(&mut *connection)
        .await?;
    sqlx::query("DELETE FROM report_case_files WHERE case_id = $1")
        .bind(case_id)
        .execute(&mut *connection)
        .await?;
    sqlx::query("UPDATE report_cases SET case_file_deleted_at = now() WHERE id = $1")
        .bind(case_id)
        .execute(connection)
        .await?;
    Ok(())
}
