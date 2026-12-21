// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt;

use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    check::{RegisterCheckError, find_unknown_entries, read_database_identity},
    entry::{Entry, MediaRemovalEntry, RedactionEntry},
    init::{RegisterActorError, resolve_actor},
    replay_article::replay_article,
    replay_profile::replay_profile_entry,
    store::{EntryKind, EntryRef, RedactionRegister, RegisterError},
};
use crate::{
    accounts::IdentityId,
    audit::{AuditEvent, record_audit_event},
    document_reads::{DocumentReads, DocumentReadsBusy},
    drafts::DraftRewriteError,
    media::{MediaId, RemovalReason, replay_media_removal},
    redactions::{errors::RedactionError, models::OpenCopies},
};

const REPLAY_LOCK_KEY: i64 = 0x7265_706c_6179_0001;

#[derive(Debug, thiserror::Error)]
pub enum ReplayError {
    #[error("no verified account has this username")]
    UnknownActor,
    #[error("the register holds no identity object")]
    RegisterIdentityMissing,
    #[error("the database and the register hold different identities")]
    IdentityMismatch,
    #[error("neither the database nor the register holds an identity")]
    NotInitialized,
    #[error("register entry {0} cannot be applied because it is malformed")]
    InvalidEntry(Uuid),
    #[error("register entry {entry} has the unsupported subject type {subject_type}")]
    UnsupportedSubject { entry: Uuid, subject_type: String },
    #[error("a neutral address could not be generated")]
    Randomness,
    #[error(transparent)]
    Busy(#[from] DocumentReadsBusy),
    #[error(transparent)]
    Register(#[from] RegisterError),
    #[error(transparent)]
    Check(#[from] RegisterCheckError),
    #[error("the entry could not be applied: {0}")]
    Revision(RedactionError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<RegisterActorError> for ReplayError {
    fn from(error: RegisterActorError) -> Self {
        match error {
            RegisterActorError::UnknownAccount => Self::UnknownActor,
            RegisterActorError::Database(error) => Self::Database(error),
        }
    }
}

impl From<RedactionError> for ReplayError {
    fn from(error: RedactionError) -> Self {
        match error {
            RedactionError::Busy(busy) => Self::Busy(busy),
            RedactionError::Database(error) => Self::Database(error),
            other => Self::Revision(other),
        }
    }
}

impl From<DraftRewriteError> for ReplayError {
    fn from(error: DraftRewriteError) -> Self {
        match error {
            DraftRewriteError::Busy(busy) => Self::Busy(busy),
            DraftRewriteError::Database(error) => Self::Database(error),
        }
    }
}

#[derive(Default)]
pub(super) struct Applied {
    pub(super) replay_id: Uuid,
    pub(super) identity_adopted: bool,
    pub(super) redacted: usize,
    pub(super) remapped: usize,
    pub(super) unchanged: usize,
    pub(super) re_resolved: usize,
    pub(super) fallbacks: usize,
    pub(super) skipped: usize,
    pub(super) head_redacted: bool,
    pub(super) title_redacted: bool,
    pub(super) address_replaced: bool,
    pub(super) open_copies: Option<OpenCopies>,
}

pub struct ReplayedEntry {
    pub entry: EntryRef,
    pub replay_id: Option<Uuid>,
    pub identity_adopted: bool,
    pub redacted: usize,
    pub remapped: usize,
    pub unchanged: usize,
    pub re_resolved: usize,
    pub fallbacks: usize,
    pub skipped: usize,
    pub open_articles: Vec<Uuid>,
    pub open_profiles: Vec<Uuid>,
}

#[derive(Default)]
pub struct ReplayReport {
    pub identity_adopted: bool,
    pub entries: Vec<ReplayedEntry>,
}

impl fmt::Display for ReplayReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.identity_adopted {
            writeln!(formatter, "register identity adopted")?;
        }
        if self.entries.is_empty() {
            writeln!(formatter, "no unknown register entries")?;
        }
        for entry in &self.entries {
            let kind = entry.entry.kind.as_str();
            let id = entry.entry.id;
            match entry.entry.kind {
                EntryKind::MediaRemoval => writeln!(formatter, "replayed {kind} {id}")?,
                EntryKind::Redaction => writeln!(
                    formatter,
                    "replayed {kind} {id} as {}: redacted {}, remapped {}, unchanged {}, \
                     re-resolved {}, fallback {}, skipped {}",
                    entry.replay_id.unwrap_or_default(),
                    entry.redacted,
                    entry.remapped,
                    entry.unchanged,
                    entry.re_resolved,
                    entry.fallbacks,
                    entry.skipped
                )?,
            }
            for article in &entry.open_articles {
                writeln!(formatter, "open copy of {id}: article {article}")?;
            }
            for profile in &entry.open_profiles {
                writeln!(formatter, "open copy of {id}: profile {profile}")?;
            }
        }
        Ok(())
    }
}

async fn identity_to_adopt(
    db: &PgPool,
    register: &RedactionRegister,
) -> Result<Option<Uuid>, ReplayError> {
    let mut connection = db.acquire().await?;
    let stored = read_database_identity(&mut connection).await?;
    let published = register.read_identity().await?;
    match (stored, published) {
        (Some(stored), Some(published)) if stored == published => Ok(None),
        (Some(_), Some(_)) => Err(ReplayError::IdentityMismatch),
        (Some(_), None) => Err(ReplayError::RegisterIdentityMissing),
        (None, Some(published)) => Ok(Some(published)),
        (None, None) => Err(ReplayError::NotInitialized),
    }
}

async fn load_unknown_entries(
    db: &PgPool,
    register: &RedactionRegister,
) -> Result<Vec<Entry>, ReplayError> {
    let mut entries = Vec::new();
    for reference in find_unknown_entries(db, register).await? {
        let bytes = register
            .read_entry(reference)
            .await?
            .ok_or(RegisterError::Malformed(reference.id))?;
        entries.push(Entry::parse(reference, &bytes)?);
    }
    entries.sort_by(|first, second| {
        (first.occurred_at(), first.reference()).cmp(&(second.occurred_at(), second.reference()))
    });
    Ok(entries)
}

pub async fn reapply_redactions(
    db: &PgPool,
    register: &RedactionRegister,
    reads: &DocumentReads,
    actor_username: Option<&str>,
) -> Result<ReplayReport, ReplayError> {
    let actor = match actor_username {
        Some(username) => Some(resolve_actor(db, username).await?),
        None => None,
    };
    let mut adopt = identity_to_adopt(db, register).await?;
    let entries = load_unknown_entries(db, register).await?;
    let mut report = ReplayReport::default();
    for entry in &entries {
        let replayed = match entry {
            Entry::Redaction(redaction) => {
                replay_redaction(db, reads, actor, redaction, adopt).await?
            }
            Entry::MediaRemoval(removal) => replay_removal(db, actor, removal).await?,
        };
        if let Some(replayed) = replayed {
            if replayed.identity_adopted {
                report.identity_adopted = true;
                adopt = None;
            }
            report.entries.push(replayed);
        }
    }
    if let Some(register_id) = adopt {
        adopt_without_entries(db, actor, register_id).await?;
        report.identity_adopted = true;
    }
    Ok(report)
}

async fn adopt_without_entries(
    db: &PgPool,
    actor: Option<IdentityId>,
    register_id: Uuid,
) -> Result<(), sqlx::Error> {
    let mut transaction = db.begin().await?;
    let inserted = sqlx::query(
        "INSERT INTO redaction_register_identity (register_id) VALUES ($1) ON CONFLICT DO NOTHING",
    )
    .bind(register_id)
    .execute(&mut *transaction)
    .await?;
    if inserted.rows_affected() == 1 {
        record_audit_event(
            &mut transaction,
            AuditEvent {
                actor,
                action: "redaction_register.adopted",
                target_type: "redaction_register",
                target_id: register_id,
                details: json!({ "source": "command_line" }),
            },
        )
        .await?;
    }
    transaction.commit().await?;
    Ok(())
}

async fn replay_redaction(
    db: &PgPool,
    reads: &DocumentReads,
    actor: Option<IdentityId>,
    entry: &RedactionEntry,
    adopt: Option<Uuid>,
) -> Result<Option<ReplayedEntry>, ReplayError> {
    let mut transaction = db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(REPLAY_LOCK_KEY)
        .execute(&mut *transaction)
        .await?;
    let known: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM redactions WHERE id = $1 OR replay_of = $1)",
    )
    .bind(entry.id)
    .fetch_one(&mut *transaction)
    .await?;
    if known {
        return Ok(None);
    }
    let applied = match entry.subject.kind.as_str() {
        "article" => replay_article(&mut transaction, reads, actor, entry, adopt).await?,
        "profile" => replay_profile_entry(&mut transaction, reads, actor, entry, adopt).await?,
        _ => {
            return Err(ReplayError::UnsupportedSubject {
                entry: entry.id,
                subject_type: entry.subject.kind.clone(),
            });
        }
    };
    transaction.commit().await?;
    tracing::info!(redaction_id = %entry.id, replay_id = %applied.replay_id, "redaction replayed");
    let (open_articles, open_profiles) =
        applied.open_copies.map_or_else(Default::default, |copies| {
            (copies.articles, copies.profiles)
        });
    Ok(Some(ReplayedEntry {
        entry: EntryRef {
            kind: EntryKind::Redaction,
            id: entry.id,
        },
        replay_id: Some(applied.replay_id),
        identity_adopted: applied.identity_adopted,
        redacted: applied.redacted,
        remapped: applied.remapped,
        unchanged: applied.unchanged,
        re_resolved: applied.re_resolved,
        fallbacks: applied.fallbacks,
        skipped: applied.skipped,
        open_articles,
        open_profiles,
    }))
}

async fn replay_removal(
    db: &PgPool,
    actor: Option<IdentityId>,
    entry: &MediaRemovalEntry,
) -> Result<Option<ReplayedEntry>, ReplayError> {
    let reason = RemovalReason::parse(&entry.reason).ok_or(ReplayError::InvalidEntry(entry.id))?;
    let mut transaction = db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(REPLAY_LOCK_KEY)
        .execute(&mut *transaction)
        .await?;
    let removed = replay_media_removal(
        &mut transaction,
        actor,
        MediaId::from(entry.id),
        reason,
        &entry.removed_at,
    )
    .await?;
    transaction.commit().await?;
    if !removed {
        return Ok(None);
    }
    Ok(Some(ReplayedEntry {
        entry: EntryRef {
            kind: EntryKind::MediaRemoval,
            id: entry.id,
        },
        replay_id: None,
        identity_adopted: false,
        redacted: 0,
        remapped: 0,
        unchanged: 0,
        re_resolved: 0,
        fallbacks: 0,
        skipped: 0,
        open_articles: Vec::new(),
        open_profiles: Vec::new(),
    }))
}
