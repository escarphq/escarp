// SPDX-License-Identifier: AGPL-3.0-only

use std::{collections::BTreeSet, fmt};

use futures_util::{StreamExt, TryStreamExt, stream};
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    check::{ENTRY_READ_CONCURRENCY, RegisterCheckError, read_database_identity, unknown_among},
    entry::{CommentRemovalEntry, Entry, MediaRemovalEntry, RedactionEntry},
    init::{RegisterActorError, resolve_actor},
    outbox::register_unregistered_removals,
    replay_article::replay_article,
    replay_profile::replay_profile_entry,
    store::{EntryKind, EntryRef, RedactionRegister, RegisterError},
    verify::{
        OutstandingRemoval, OutstandingRemovals, block_start, find_outstanding, record_outstanding,
    },
};
use crate::{
    accounts::IdentityId,
    articles::replay_comment_removal,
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
    #[error(
        "--actor <username> is required because the database holds verified accounts; it may \
         only be left out when the database holds no verified account"
    )]
    ActorRequired,
    #[error("removals of the register are outstanding, the instance stays closed ({0})")]
    Outstanding(OutstandingRemovals),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ReplayRun {
    First,
    Repeated,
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
    pub(super) unresolved: usize,
    pub(super) drafts: usize,
    pub(super) addresses: usize,
    pub(super) missing_addresses: usize,
    pub(super) addresses_unidentified: bool,
    pub(super) title_redacted: bool,
    pub(super) address_replaced: bool,
    pub(super) open_copies: Option<OpenCopies>,
}

pub struct ReplayedEntry {
    pub entry: EntryRef,
    pub is_repeated: bool,
    pub replay_id: Option<Uuid>,
    pub identity_adopted: bool,
    pub redacted: usize,
    pub remapped: usize,
    pub unchanged: usize,
    pub re_resolved: usize,
    pub fallbacks: usize,
    pub skipped: usize,
    pub unresolved: usize,
    pub drafts: usize,
    pub addresses: usize,
    pub missing_addresses: usize,
    pub addresses_unidentified: bool,
    pub open_articles: Vec<Uuid>,
    pub open_profiles: Vec<Uuid>,
}

#[derive(Default)]
pub struct ReplayReport {
    pub identity_adopted: bool,
    pub entries: Vec<ReplayedEntry>,
    pub verified: usize,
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
                EntryKind::MediaRemoval | EntryKind::CommentRemoval => {
                    writeln!(formatter, "replayed {kind} {id}")?;
                }
                EntryKind::Redaction => writeln!(
                    formatter,
                    "replayed {kind} {id} as {}: redacted {}, remapped {}, unchanged {}, \
                     re-resolved {}, fallback {}, skipped {}, unresolved {}, drafts {}, \
                     addresses {}, missing addresses {}",
                    entry.replay_id.unwrap_or_default(),
                    entry.redacted,
                    entry.remapped,
                    entry.unchanged,
                    entry.re_resolved,
                    entry.fallbacks,
                    entry.skipped,
                    entry.unresolved,
                    entry.drafts,
                    entry.addresses,
                    entry.missing_addresses
                )?,
            }
            if entry.is_repeated {
                writeln!(formatter, "repeated {kind} {id} because it was outstanding")?;
            }
            if entry.addresses_unidentified {
                writeln!(
                    formatter,
                    "removed every earlier address for {id} because this database cannot \
                     identify the recorded ones"
                )?;
            }
            for article in &entry.open_articles {
                writeln!(formatter, "open copy of {id}: article {article}")?;
            }
            for profile in &entry.open_profiles {
                writeln!(formatter, "open copy of {id}: profile {profile}")?;
            }
        }
        writeln!(formatter, "verified {} register entries", self.verified)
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

async fn load_entries(
    register: &RedactionRegister,
    references: &[EntryRef],
) -> Result<Vec<Entry>, ReplayError> {
    let mut entries: Vec<Entry> = stream::iter(references.iter().copied())
        .map(|reference| async move {
            let bytes = register
                .read_entry(reference)
                .await?
                .ok_or(RegisterError::Malformed(reference.id))?;
            Entry::parse(reference, &bytes)
        })
        .buffer_unordered(ENTRY_READ_CONCURRENCY)
        .try_collect()
        .await?;
    entries.sort_by(|first, second| {
        (first.occurred_at(), first.reference()).cmp(&(second.occurred_at(), second.reference()))
    });
    Ok(entries)
}

async fn resolve_replay_actor(
    db: &PgPool,
    username: Option<&str>,
) -> Result<Option<IdentityId>, ReplayError> {
    if let Some(username) = username {
        return Ok(Some(resolve_actor(db, username).await?));
    }
    let holds_verified_account: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM users WHERE verification_deadline IS NULL)",
    )
    .fetch_one(db)
    .await?;
    if holds_verified_account {
        return Err(ReplayError::ActorRequired);
    }
    Ok(None)
}

pub async fn reapply_redactions(
    db: &PgPool,
    register: &RedactionRegister,
    reads: &DocumentReads,
    actor_username: Option<&str>,
) -> Result<ReplayReport, ReplayError> {
    let actor = resolve_replay_actor(db, actor_username).await?;
    let mut adopt = identity_to_adopt(db, register).await?;
    let register_id = register
        .read_identity()
        .await?
        .ok_or(ReplayError::RegisterIdentityMissing)?;
    let references = register.list_entries().await?;
    let entries = load_entries(register, &references).await?;
    let unknown: BTreeSet<EntryRef> = unknown_among(db, &references).await?.into_iter().collect();
    block_start(db, register_id).await?;

    let mut report = ReplayReport::default();
    for entry in &entries {
        if !unknown.contains(&entry.reference()) {
            continue;
        }
        let replayed = replay_entry(db, reads, actor, entry, adopt, ReplayRun::First).await?;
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
    register_unregistered_removals(db, register).await?;

    for entry in &entries {
        if verify_entry(db, reads, entry).await?.is_none() {
            continue;
        }
        let repeated = replay_entry(db, reads, actor, entry, None, ReplayRun::Repeated).await?;
        report.entries.extend(repeated);
    }
    let mut outstanding = Vec::new();
    for entry in &entries {
        outstanding.extend(verify_entry(db, reads, entry).await?);
    }
    record_outstanding(db, &outstanding).await?;
    if !outstanding.is_empty() {
        return Err(ReplayError::Outstanding(OutstandingRemovals(outstanding)));
    }
    report.verified = entries.len();
    Ok(report)
}

async fn verify_entry(
    db: &PgPool,
    reads: &DocumentReads,
    entry: &Entry,
) -> Result<Option<OutstandingRemoval>, ReplayError> {
    let mut transaction = db.begin().await?;
    let outstanding = find_outstanding(&mut transaction, reads, entry).await?;
    transaction.rollback().await?;
    Ok(outstanding)
}

async fn replay_entry(
    db: &PgPool,
    reads: &DocumentReads,
    actor: Option<IdentityId>,
    entry: &Entry,
    adopt: Option<Uuid>,
    run: ReplayRun,
) -> Result<Option<ReplayedEntry>, ReplayError> {
    let mut transaction = db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(REPLAY_LOCK_KEY)
        .execute(&mut *transaction)
        .await?;
    let replayed = match entry {
        Entry::Redaction(redaction) => {
            replay_redaction(&mut transaction, reads, actor, redaction, adopt, run).await?
        }
        Entry::MediaRemoval(removal) => {
            replay_removal(&mut transaction, actor, removal, run).await?
        }
        Entry::CommentRemoval(removal) => {
            replay_comment_event(&mut transaction, actor, removal, run).await?
        }
    };
    if replayed.is_none() {
        return Ok(None);
    }
    if let Some(outstanding) = find_outstanding(&mut transaction, reads, entry).await? {
        transaction.rollback().await?;
        let outstanding = vec![outstanding];
        record_outstanding(db, &outstanding).await?;
        return Err(ReplayError::Outstanding(OutstandingRemovals(outstanding)));
    }
    transaction.commit().await?;
    Ok(replayed)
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
    connection: &mut PgConnection,
    reads: &DocumentReads,
    actor: Option<IdentityId>,
    entry: &RedactionEntry,
    adopt: Option<Uuid>,
    run: ReplayRun,
) -> Result<Option<ReplayedEntry>, ReplayError> {
    let known: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM redactions WHERE id = $1 OR replay_of = $1)",
    )
    .bind(entry.id)
    .fetch_one(&mut *connection)
    .await?;
    if known && run == ReplayRun::First {
        return Ok(None);
    }
    let applied = match entry.subject.kind.as_str() {
        "article" => replay_article(connection, reads, actor, entry, adopt, run).await?,
        "profile" => replay_profile_entry(connection, reads, actor, entry, adopt, run).await?,
        _ => {
            return Err(ReplayError::UnsupportedSubject {
                entry: entry.id,
                subject_type: entry.subject.kind.clone(),
            });
        }
    };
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
        is_repeated: run == ReplayRun::Repeated,
        replay_id: Some(applied.replay_id),
        identity_adopted: applied.identity_adopted,
        redacted: applied.redacted,
        remapped: applied.remapped,
        unchanged: applied.unchanged,
        re_resolved: applied.re_resolved,
        fallbacks: applied.fallbacks,
        skipped: applied.skipped,
        unresolved: applied.unresolved,
        drafts: applied.drafts,
        addresses: applied.addresses,
        missing_addresses: applied.missing_addresses,
        addresses_unidentified: applied.addresses_unidentified,
        open_articles,
        open_profiles,
    }))
}

async fn replay_removal(
    connection: &mut PgConnection,
    actor: Option<IdentityId>,
    entry: &MediaRemovalEntry,
    run: ReplayRun,
) -> Result<Option<ReplayedEntry>, ReplayError> {
    let reason = RemovalReason::parse(&entry.reason).ok_or(ReplayError::InvalidEntry(entry.id))?;
    let removed = replay_media_removal(
        connection,
        actor,
        MediaId::from(entry.id),
        reason,
        &entry.removed_at,
    )
    .await?;
    if !removed {
        return Ok(None);
    }
    Ok(Some(replayed_removal(
        EntryKind::MediaRemoval,
        entry.id,
        run,
    )))
}

async fn replay_comment_event(
    connection: &mut PgConnection,
    actor: Option<IdentityId>,
    entry: &CommentRemovalEntry,
    run: ReplayRun,
) -> Result<Option<ReplayedEntry>, ReplayError> {
    let is_repeated = run == ReplayRun::Repeated;
    let is_replayed = replay_comment_removal(connection, actor, &entry.event, is_repeated).await?;
    Ok(is_replayed.then(|| replayed_removal(EntryKind::CommentRemoval, entry.event.id, run)))
}

fn replayed_removal(kind: EntryKind, id: Uuid, run: ReplayRun) -> ReplayedEntry {
    ReplayedEntry {
        entry: EntryRef { kind, id },
        is_repeated: run == ReplayRun::Repeated,
        replay_id: None,
        identity_adopted: false,
        redacted: 0,
        remapped: 0,
        unchanged: 0,
        re_resolved: 0,
        fallbacks: 0,
        skipped: 0,
        unresolved: 0,
        drafts: 0,
        addresses: 0,
        missing_addresses: 0,
        addresses_unidentified: false,
        open_articles: Vec::new(),
        open_profiles: Vec::new(),
    }
}
