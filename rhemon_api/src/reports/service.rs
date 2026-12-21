// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::json;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    crypto::{ReportEncryptionKey, SealError},
    models::{
        AffectedIds, CaseDetail, CaseFileView, CaseFilter, CasePage, CaseStatus, CaseView,
        Decision, EventKind, EventView, ReportTarget, ReportTargetType, ReportedComment, Urgency,
    },
    repository::{self, CaseChange, LockedCase, NewEvent, SealedCaseFile, Stamp},
    validation::{MAX_NOTE_CHARACTERS, ReportField, ReportSubmission, parse_affected, parse_text},
};
use crate::{
    accounts::{IdentityId, Username, find_active_identity, find_verified_user_by_username},
    articles::{ArticleId, article_exists, find_comment_text, find_subject_of_revision},
    audit::{AuditEvent, record_audit_event},
    media::{FindMediaError, MediaId, find_visible_media},
    pagination::PageSize,
    permissions::{Permission, RoleError, authorize, authorize_in_transaction},
};

const AUDIT_TARGET: &str = "report_case";
const FIELD_TARGET_URL: &str = "target_url";
const FIELD_DESCRIPTION: &str = "description";
const FIELD_CONTACT_EMAIL: &str = "contact_email";
const FIELD_REPORTED_COMMENT: &str = "reported_comment";
const REPORT_PERMISSION: [Permission; 1] = [Permission::ReportsManage];

#[derive(Debug, thiserror::Error)]
pub(crate) enum ReportError {
    #[error("reports cannot be processed because no encryption key is configured")]
    Unavailable,
    #[error("the report is invalid")]
    InvalidReport(ReportField),
    #[error("the case does not exist")]
    NotFound,
    #[error("the case event is invalid")]
    InvalidEvent(&'static str),
    #[error("the assignee must be a verified account that may manage reports")]
    InvalidAssignee,
    #[error("the event is not allowed in the current state of the case")]
    InvalidTransition,
    #[error("the case file has been deleted")]
    CaseFileDeleted,
    #[error(transparent)]
    Permission(#[from] RoleError),
    #[error("failed to protect case data")]
    Seal(#[from] SealError),
    #[error("the stored copy of the reported comment is malformed")]
    MalformedComment(#[source] serde_json::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub(crate) struct EventRequest {
    pub(crate) kind: String,
    pub(crate) note: Option<String>,
    pub(crate) urgency: Option<String>,
    pub(crate) decision: Option<String>,
    pub(crate) assigned_to: Option<String>,
    pub(crate) affected: Option<AffectedIds>,
}

struct EventPlan {
    kind: EventKind,
    status_after: CaseStatus,
    note: Option<String>,
    urgency: Option<Urgency>,
    decision: Option<Decision>,
    assignee: Option<Username>,
    affected: Option<AffectedIds>,
}

pub(crate) async fn submit_report(
    db: &PgPool,
    key: Option<&ReportEncryptionKey>,
    submission: ReportSubmission,
) -> Result<String, ReportError> {
    let key = key.ok_or(ReportError::Unavailable)?;
    let case_id = Uuid::now_v7();
    let mut transaction = db.begin().await?;
    let reported_comment = match submission.target {
        Some(target) => find_public_target(&mut transaction, target).await?,
        None => None,
    };
    let file = SealedCaseFile {
        target_url: key.seal(case_id, FIELD_TARGET_URL, &submission.target_url)?,
        description: key.seal(case_id, FIELD_DESCRIPTION, &submission.description)?,
        contact_email: key.seal(case_id, FIELD_CONTACT_EMAIL, &submission.contact_email)?,
        reported_comment: reported_comment
            .map(|comment| key.seal(case_id, FIELD_REPORTED_COMMENT, &json!(comment).to_string()))
            .transpose()?,
    };
    let (year, number) = repository::next_case_number(&mut transaction).await?;
    let case_reference = format!("{year}-{number:06}");
    repository::insert_case(
        &mut transaction,
        case_id,
        &case_reference,
        submission.category,
        submission.target,
    )
    .await?;
    repository::insert_case_file(&mut transaction, case_id, &file).await?;
    repository::insert_event(
        &mut transaction,
        &NewEvent {
            id: Uuid::now_v7(),
            case_id,
            kind: EventKind::Received.as_str(),
            actor_id: None,
            status_after: CaseStatus::Received.as_str(),
            urgency: None,
            decision: None,
            assigned_to: None,
            has_note: false,
        },
    )
    .await?;
    transaction.commit().await?;
    Ok(case_reference)
}

async fn find_public_target(
    connection: &mut PgConnection,
    target: ReportTarget,
) -> Result<Option<ReportedComment>, ReportError> {
    let mut reported_comment = None;
    let is_public = match target.target_type {
        ReportTargetType::Article => article_exists(connection, ArticleId::from(target.id)).await?,
        ReportTargetType::Revision => find_subject_of_revision(connection, target.id)
            .await?
            .is_some(),
        ReportTargetType::Account => find_active_identity(connection, target.id).await?.is_some(),
        ReportTargetType::Media => {
            match find_visible_media(connection, MediaId::from(target.id), None).await {
                Ok(_) => true,
                Err(FindMediaError::NotFound | FindMediaError::Removed) => false,
                Err(FindMediaError::Database(error)) => return Err(error.into()),
            }
        }
        ReportTargetType::Comment => {
            reported_comment = find_comment_text(connection, target.id)
                .await?
                .filter(|comment| !comment.is_deleted)
                .and_then(|comment| {
                    Some(ReportedComment {
                        article_id: comment.article_id.as_uuid(),
                        author_id: comment.author_id.as_uuid(),
                        text: comment.text?,
                    })
                });
            reported_comment.is_some()
        }
    };
    if !is_public {
        return Err(ReportError::InvalidReport(ReportField::Target));
    }
    Ok(reported_comment)
}

pub(crate) async fn list_cases(
    db: &PgPool,
    actor: IdentityId,
    filter: &CaseFilter,
    before: Option<Uuid>,
    page_size: PageSize,
) -> Result<CasePage, ReportError> {
    authorize(db, actor, &REPORT_PERMISSION).await?;
    let limit = usize::from(page_size.get());
    let mut cases =
        repository::list_cases(db, filter, before, i64::from(page_size.get()) + 1).await?;
    let has_more = cases.len() > limit;
    cases.truncate(limit);
    let next_cursor = cases.last().filter(|_| has_more).map(|case| case.id);
    Ok(CasePage { cases, next_cursor })
}

pub(crate) async fn show_case(
    db: &PgPool,
    key: Option<&ReportEncryptionKey>,
    actor: IdentityId,
    case_reference: &str,
) -> Result<CaseDetail, ReportError> {
    authorize(db, actor, &REPORT_PERMISSION).await?;
    let mut transaction = db.begin().await?;
    authorize_in_transaction(&mut transaction, actor, &REPORT_PERMISSION).await?;
    let case = repository::find_case(&mut *transaction, case_reference)
        .await?
        .ok_or(ReportError::NotFound)?;
    let sealed_file = repository::find_case_file(&mut transaction, case.id).await?;
    let sealed_events = repository::list_events(&mut transaction, case.id).await?;

    let case_file = sealed_file
        .map(|file| open_case_file(key.ok_or(ReportError::Unavailable)?, case.id, &file))
        .transpose()?;
    let mut events = Vec::with_capacity(sealed_events.len());
    for sealed in sealed_events {
        let mut view = sealed.view;
        if let Some(note) = sealed.sealed_note {
            let key = key.ok_or(ReportError::Unavailable)?;
            view.note = Some(key.open(case.id, &note_field(view.id), &note)?);
        }
        events.push(view);
    }

    record_audit_event(
        &mut transaction,
        AuditEvent {
            actor: Some(actor),
            action: "report.case_viewed",
            target_type: AUDIT_TARGET,
            target_id: case.id,
            details: json!({ "case_reference": case.case_reference }),
        },
    )
    .await?;
    transaction.commit().await?;
    Ok(CaseDetail {
        case,
        case_file,
        events,
    })
}

fn open_case_file(
    key: &ReportEncryptionKey,
    case_id: Uuid,
    file: &SealedCaseFile,
) -> Result<CaseFileView, ReportError> {
    let reported_comment = file
        .reported_comment
        .as_deref()
        .map(|sealed| {
            let copy = key.open(case_id, FIELD_REPORTED_COMMENT, sealed)?;
            serde_json::from_str(&copy).map_err(ReportError::MalformedComment)
        })
        .transpose()?;
    Ok(CaseFileView {
        target_url: key.open(case_id, FIELD_TARGET_URL, &file.target_url)?,
        description: key.open(case_id, FIELD_DESCRIPTION, &file.description)?,
        contact_email: key.open(case_id, FIELD_CONTACT_EMAIL, &file.contact_email)?,
        reported_comment,
    })
}

fn note_field(event_id: Uuid) -> String {
    format!("note:{event_id}")
}

pub(crate) async fn add_event(
    db: &PgPool,
    key: Option<&ReportEncryptionKey>,
    actor: IdentityId,
    case_reference: &str,
    request: &EventRequest,
) -> Result<(CaseView, EventView), ReportError> {
    authorize(db, actor, &REPORT_PERMISSION).await?;
    let mut transaction = db.begin().await?;
    authorize_in_transaction(&mut transaction, actor, &REPORT_PERMISSION).await?;
    let case = repository::lock_case(&mut transaction, case_reference)
        .await?
        .ok_or(ReportError::NotFound)?;
    let status = CaseStatus::parse(&case.status).ok_or(ReportError::InvalidTransition)?;
    let plan = plan_event(status, request)?;

    if plan.note.is_some() && case.case_file_deleted {
        return Err(ReportError::CaseFileDeleted);
    }
    let assigned_to = match &plan.assignee {
        Some(username) => Some(find_assignee(&mut transaction, username).await?),
        None => case.assigned_to,
    };
    let event_id = Uuid::now_v7();
    let sealed_note = plan
        .note
        .as_deref()
        .map(|note| {
            key.ok_or(ReportError::Unavailable)?
                .seal(case.id, &note_field(event_id), note)
                .map_err(ReportError::from)
        })
        .transpose()?;

    let change = build_change(&case, &plan, assigned_to);
    repository::update_case(&mut transaction, case.id, &change).await?;
    repository::insert_event(
        &mut transaction,
        &NewEvent {
            id: event_id,
            case_id: case.id,
            kind: plan.kind.as_str(),
            actor_id: Some(actor.as_uuid()),
            status_after: plan.status_after.as_str(),
            urgency: plan.urgency.map(Urgency::as_str),
            decision: plan.decision.map(Decision::as_str),
            assigned_to: plan.assignee.as_ref().and(assigned_to),
            has_note: sealed_note.is_some(),
        },
    )
    .await?;
    if let Some(note) = &sealed_note {
        repository::insert_note(&mut transaction, event_id, case.id, note).await?;
    }
    record_audit_event(
        &mut transaction,
        AuditEvent {
            actor: Some(actor),
            action: "report.updated",
            target_type: AUDIT_TARGET,
            target_id: case.id,
            details: json!({
                "case_reference": case_reference,
                "event": plan.kind.as_str(),
                "status": plan.status_after.as_str(),
            }),
        },
    )
    .await?;
    let updated = repository::find_case(&mut *transaction, case_reference)
        .await?
        .ok_or(ReportError::NotFound)?;
    let mut event = repository::list_events(&mut transaction, case.id)
        .await?
        .into_iter()
        .map(|sealed| sealed.view)
        .find(|view| view.id == event_id)
        .ok_or(ReportError::NotFound)?;
    event.note = plan.note;
    transaction.commit().await?;
    Ok((updated, event))
}

async fn find_assignee(
    transaction: &mut PgConnection,
    username: &Username,
) -> Result<Uuid, ReportError> {
    let assignee = find_verified_user_by_username(&mut *transaction, username)
        .await?
        .ok_or(ReportError::InvalidAssignee)?;
    authorize_in_transaction(transaction, assignee, &REPORT_PERMISSION)
        .await
        .map_err(|error| match error {
            RoleError::PermissionDenied => ReportError::InvalidAssignee,
            error => error.into(),
        })?;
    Ok(assignee.as_uuid())
}

fn plan_event(status: CaseStatus, request: &EventRequest) -> Result<EventPlan, ReportError> {
    let kind = EventKind::parse(&request.kind)
        .filter(|kind| !matches!(kind, EventKind::Received | EventKind::CaseFileDeleted))
        .ok_or(ReportError::InvalidEvent("kind"))?;
    let note = request
        .note
        .as_deref()
        .map(|note| parse_text(note, MAX_NOTE_CHARACTERS).ok_or(ReportError::InvalidEvent("note")))
        .transpose()?;

    let accepts_urgency = matches!(kind, EventKind::UrgencySet | EventKind::Assessment);
    let accepts_affected = matches!(kind, EventKind::Assessment | EventKind::Decided);
    let urgency = optional_field(request.urgency.as_deref(), "urgency", accepts_urgency)?
        .map(|value| Urgency::parse(value).ok_or(ReportError::InvalidEvent("urgency")))
        .transpose()?;
    let decision = optional_field(
        request.decision.as_deref(),
        "decision",
        kind == EventKind::Decided,
    )?
    .map(|value| Decision::parse(value).ok_or(ReportError::InvalidEvent("decision")))
    .transpose()?;
    let assignee = optional_field(
        request.assigned_to.as_deref(),
        "assigned_to",
        kind == EventKind::Assigned,
    )?
    .map(|value| Username::parse(value).map_err(|_| ReportError::InvalidEvent("assigned_to")))
    .transpose()?;
    if request.affected.is_some() && !accepts_affected {
        return Err(ReportError::InvalidEvent("affected"));
    }
    if let Some(affected) = &request.affected
        && !parse_affected(affected)
    {
        return Err(ReportError::InvalidEvent("affected"));
    }
    if (kind == EventKind::UrgencySet && urgency.is_none())
        || (kind == EventKind::Decided && decision.is_none())
        || (kind == EventKind::Assigned && assignee.is_none())
    {
        return Err(ReportError::InvalidEvent(match kind {
            EventKind::UrgencySet => "urgency",
            EventKind::Decided => "decision",
            _ => "assigned_to",
        }));
    }

    let status_after = next_status(status, kind).ok_or(ReportError::InvalidTransition)?;
    Ok(EventPlan {
        kind,
        status_after,
        note,
        urgency,
        decision,
        assignee,
        affected: request.affected.clone(),
    })
}

fn optional_field<'a>(
    value: Option<&'a str>,
    name: &'static str,
    accepted: bool,
) -> Result<Option<&'a str>, ReportError> {
    match value {
        Some(_) if !accepted => Err(ReportError::InvalidEvent(name)),
        value => Ok(value),
    }
}

fn next_status(status: CaseStatus, kind: EventKind) -> Option<CaseStatus> {
    use CaseStatus::{Acknowledged, Closed, Decided, InReview, Received};
    match (kind, status) {
        (EventKind::Acknowledged, Received) => Some(Acknowledged),
        (EventKind::Assessment, Acknowledged | InReview) => Some(InReview),
        (EventKind::Decided, InReview) => Some(Decided),
        (EventKind::Closed, Decided) => Some(Closed),
        (EventKind::Reopened, Closed) => Some(InReview),
        (EventKind::ReporterInformed | EventKind::AuthorsInformed, Decided) => Some(Decided),
        (EventKind::UrgencySet | EventKind::Assigned, status) if status != Closed => Some(status),
        (EventKind::Note, status) => Some(status),
        _ => None,
    }
}

fn build_change(case: &LockedCase, plan: &EventPlan, assigned_to: Option<Uuid>) -> CaseChange {
    let stamp = |stamped: EventKind, stamp: Stamp| {
        if plan.kind == stamped {
            stamp
        } else {
            Stamp::Keep
        }
    };
    let reopened = plan.kind == EventKind::Reopened;
    CaseChange {
        status: plan.status_after.as_str().to_owned(),
        urgency: plan
            .urgency
            .map(|urgency| urgency.as_str().to_owned())
            .or_else(|| case.urgency.clone()),
        decision: if reopened {
            None
        } else {
            plan.decision
                .map(|decision| decision.as_str().to_owned())
                .or_else(|| case.decision.clone())
        },
        affected: plan
            .affected
            .as_ref()
            .map_or_else(|| case.affected.clone(), |affected| json!(affected)),
        assigned_to,
        acknowledged_at: stamp(EventKind::Acknowledged, Stamp::Set),
        assessed_at: stamp(EventKind::Assessment, Stamp::SetIfMissing),
        decided_at: if reopened {
            Stamp::Clear
        } else {
            stamp(EventKind::Decided, Stamp::Set)
        },
        closed_at: if reopened {
            Stamp::Clear
        } else {
            stamp(EventKind::Closed, Stamp::Set)
        },
    }
}

pub(crate) async fn delete_case_file(
    db: &PgPool,
    actor: IdentityId,
    case_reference: &str,
) -> Result<(), ReportError> {
    authorize(db, actor, &REPORT_PERMISSION).await?;
    let mut transaction = db.begin().await?;
    authorize_in_transaction(&mut transaction, actor, &REPORT_PERMISSION).await?;
    let case = repository::lock_case(&mut transaction, case_reference)
        .await?
        .ok_or(ReportError::NotFound)?;
    if case.case_file_deleted {
        return Ok(());
    }
    repository::erase_case_file(&mut transaction, case.id).await?;
    repository::insert_event(
        &mut transaction,
        &NewEvent {
            id: Uuid::now_v7(),
            case_id: case.id,
            kind: EventKind::CaseFileDeleted.as_str(),
            actor_id: Some(actor.as_uuid()),
            status_after: &case.status,
            urgency: None,
            decision: None,
            assigned_to: None,
            has_note: false,
        },
    )
    .await?;
    record_audit_event(
        &mut transaction,
        AuditEvent {
            actor: Some(actor),
            action: "report.case_file_deleted",
            target_type: AUDIT_TARGET,
            target_id: case.id,
            details: json!({ "case_reference": case_reference }),
        },
    )
    .await?;
    transaction.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(kind: &str) -> EventRequest {
        EventRequest {
            kind: kind.to_owned(),
            note: None,
            urgency: None,
            decision: None,
            assigned_to: None,
            affected: None,
        }
    }

    fn status_after(status: CaseStatus, kind: &str) -> Option<CaseStatus> {
        let mut request = request(kind);
        match kind {
            "decided" => request.decision = Some("no_action".to_owned()),
            "urgency_set" => request.urgency = Some("urgent".to_owned()),
            "assigned" => request.assigned_to = Some("alice".to_owned()),
            _ => {}
        }
        plan_event(status, &request)
            .ok()
            .map(|plan| plan.status_after)
    }

    #[test]
    fn follows_the_main_path() {
        use CaseStatus::*;
        assert_eq!(status_after(Received, "acknowledged"), Some(Acknowledged));
        assert_eq!(status_after(Acknowledged, "assessment"), Some(InReview));
        assert_eq!(status_after(InReview, "assessment"), Some(InReview));
        assert_eq!(status_after(InReview, "decided"), Some(Decided));
        assert_eq!(status_after(Decided, "reporter_informed"), Some(Decided));
        assert_eq!(status_after(Decided, "authors_informed"), Some(Decided));
        assert_eq!(status_after(Decided, "closed"), Some(Closed));
        assert_eq!(status_after(Closed, "reopened"), Some(InReview));
    }

    #[test]
    fn rejects_skipped_and_repeated_steps() {
        use CaseStatus::*;
        assert_eq!(status_after(Received, "assessment"), None);
        assert_eq!(status_after(Received, "decided"), None);
        assert_eq!(status_after(Acknowledged, "decided"), None);
        assert_eq!(status_after(InReview, "closed"), None);
        assert_eq!(status_after(Acknowledged, "acknowledged"), None);
        assert_eq!(status_after(InReview, "reopened"), None);
        assert_eq!(status_after(InReview, "reporter_informed"), None);
    }

    #[test]
    fn closed_cases_accept_only_notes_and_reopening() {
        use CaseStatus::Closed;
        for kind in [
            "acknowledged",
            "assessment",
            "urgency_set",
            "assigned",
            "decided",
            "reporter_informed",
            "authors_informed",
            "closed",
        ] {
            assert_eq!(status_after(Closed, kind), None, "{kind}");
        }
        assert_eq!(status_after(Closed, "note"), Some(Closed));
        assert_eq!(status_after(Closed, "reopened"), Some(CaseStatus::InReview));
    }

    #[test]
    fn allows_notes_urgency_and_assignment_while_open() {
        for status in [
            CaseStatus::Received,
            CaseStatus::Acknowledged,
            CaseStatus::InReview,
            CaseStatus::Decided,
        ] {
            for kind in ["note", "urgency_set", "assigned"] {
                assert_eq!(status_after(status, kind), Some(status), "{kind}");
            }
        }
    }

    #[test]
    fn rejects_unknown_internal_and_misplaced_fields() {
        let status = CaseStatus::InReview;
        for kind in ["received", "case_file_deleted", "unknown"] {
            assert!(matches!(
                plan_event(status, &request(kind)),
                Err(ReportError::InvalidEvent("kind"))
            ));
        }
        let mut misplaced = request("note");
        misplaced.decision = Some("no_action".to_owned());
        assert!(matches!(
            plan_event(status, &misplaced),
            Err(ReportError::InvalidEvent("decision"))
        ));
        assert!(matches!(
            plan_event(status, &request("decided")),
            Err(ReportError::InvalidEvent("decision"))
        ));
        let mut invalid_decision = request("decided");
        invalid_decision.decision = Some("maybe".to_owned());
        assert!(matches!(
            plan_event(status, &invalid_decision),
            Err(ReportError::InvalidEvent("decision"))
        ));
        let mut blank_note = request("note");
        blank_note.note = Some("  ".to_owned());
        assert!(matches!(
            plan_event(status, &blank_note),
            Err(ReportError::InvalidEvent("note"))
        ));
        assert!(matches!(
            plan_event(status, &request("urgency_set")),
            Err(ReportError::InvalidEvent("urgency"))
        ));
        assert!(matches!(
            plan_event(status, &request("assigned")),
            Err(ReportError::InvalidEvent("assigned_to"))
        ));
    }
}
