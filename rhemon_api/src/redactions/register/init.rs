// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt;

use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    delivery::{DeliveryError, deliver_due_entries},
    outbox::{enqueue_entry, find_unqueued_removals},
    store::{EntryKind, EntryWrite, RedactionRegister, RegisterError},
};
use crate::{
    accounts::{IdentityId, Username, find_verified_user_by_username},
    audit::{AuditEvent, record_audit_event},
};

const REGISTER_LOCK_KEY: i64 = 0x7265_6769_7374_7279;

#[derive(Debug, thiserror::Error)]
pub enum RegisterActorError {
    #[error("no verified account has this username")]
    UnknownAccount,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum InitRegisterError {
    #[error("no takedown register is configured")]
    NotConfigured,
    #[error("no verified account has this username")]
    UnknownAccount,
    #[error("the register location already holds objects")]
    LocationNotEmpty,
    #[error("the database already holds a register identity, a redaction or an outbox row")]
    DatabaseNotEmpty,
    #[error(
        "the database already holds content (articles, media, profile documents or other \
         accounts). If it was restored from a backup, configure the original takedown register \
         instead of initializing a new one, which would forget every earlier removal. If no \
         takedown register ever existed for this installation, repeat the command with \
         --no-previous-register"
    )]
    PreviousRegisterPossible,
    #[error("the register identity object could not be created")]
    IdentityNotCreated,
    #[error(transparent)]
    Delivery(#[from] DeliveryError),
    #[error(transparent)]
    Register(#[from] RegisterError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<RegisterActorError> for InitRegisterError {
    fn from(error: RegisterActorError) -> Self {
        match error {
            RegisterActorError::UnknownAccount => Self::UnknownAccount,
            RegisterActorError::Database(error) => Self::Database(error),
        }
    }
}

pub(super) async fn resolve_actor(
    db: &PgPool,
    username: &str,
) -> Result<IdentityId, RegisterActorError> {
    let username = Username::parse(username).map_err(|_| RegisterActorError::UnknownAccount)?;
    find_verified_user_by_username(db, &username)
        .await?
        .ok_or(RegisterActorError::UnknownAccount)
}

#[derive(Debug, Clone, Copy)]
pub struct InitRegisterReport {
    pub register_id: Uuid,
    pub identity_adopted: bool,
    pub media_removals_queued: usize,
    pub media_removals_written: usize,
    pub comment_removals_queued: usize,
    pub comment_removals_written: usize,
}

impl fmt::Display for InitRegisterReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "takedown register {} initialized; {} removed media queued, {} written, {} pending \
             for the running server; {} comment removals queued, {} written, {} pending",
            self.register_id,
            self.media_removals_queued,
            self.media_removals_written,
            self.media_removals_queued
                .saturating_sub(self.media_removals_written),
            self.comment_removals_queued,
            self.comment_removals_written,
            self.comment_removals_queued
                .saturating_sub(self.comment_removals_written)
        )?;
        if self.identity_adopted {
            write!(
                formatter,
                "\nthe location already held this identity without any entry, as an interrupted \
                 initialization leaves it; make sure that no other installation uses this location"
            )?;
        }
        Ok(())
    }
}

pub async fn init_redaction_register(
    db: &PgPool,
    register: Option<&RedactionRegister>,
    actor_username: Option<&str>,
    no_previous_register: bool,
) -> Result<InitRegisterReport, InitRegisterError> {
    let register = register.ok_or(InitRegisterError::NotConfigured)?;
    let actor = match actor_username {
        Some(username) => Some(resolve_actor(db, username).await?),
        None => None,
    };
    let adopted_identity = identity_left_by_interrupted_init(register).await?;
    let mut transaction = db.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(REGISTER_LOCK_KEY)
        .execute(&mut *transaction)
        .await?;
    let holds_rows: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM redaction_register_identity)
             OR EXISTS (SELECT 1 FROM redactions)
             OR EXISTS (SELECT 1 FROM redaction_register_outbox)",
    )
    .fetch_one(&mut *transaction)
    .await?;
    if holds_rows {
        return Err(InitRegisterError::DatabaseNotEmpty);
    }
    if !no_previous_register && holds_content(&mut transaction, actor).await? {
        return Err(InitRegisterError::PreviousRegisterPossible);
    }
    let register_id = adopted_identity.unwrap_or_else(Uuid::now_v7);
    sqlx::query("INSERT INTO redaction_register_identity (register_id) VALUES ($1)")
        .bind(register_id)
        .execute(&mut *transaction)
        .await?;
    let removals = find_unqueued_removals(&mut transaction).await?;
    for entry in &removals {
        enqueue_entry(&mut transaction, *entry).await?;
    }
    let count_queued = |kind| removals.iter().filter(|entry| entry.kind == kind).count();
    let media_removals_queued = count_queued(EntryKind::MediaRemoval);
    let comment_removals_queued = count_queued(EntryKind::CommentRemoval);
    record_audit_event(
        &mut transaction,
        AuditEvent {
            actor,
            action: "redaction_register.initialized",
            target_type: "redaction_register",
            target_id: register_id,
            details: json!({
                "source": "command_line",
                "identity_adopted": adopted_identity.is_some(),
                "media_removals_queued": media_removals_queued,
                "comment_removals_queued": comment_removals_queued,
            }),
        },
    )
    .await?;
    if adopted_identity.is_none()
        && register.put_identity(register_id).await? != EntryWrite::Written
    {
        return Err(InitRegisterError::IdentityNotCreated);
    }
    transaction.commit().await?;
    while deliver_due_entries(db, register).await? > 0 {}
    Ok(InitRegisterReport {
        register_id,
        identity_adopted: adopted_identity.is_some(),
        media_removals_queued,
        media_removals_written: count_written(db, EntryKind::MediaRemoval).await?,
        comment_removals_queued,
        comment_removals_written: count_written(db, EntryKind::CommentRemoval).await?,
    })
}

async fn count_written(db: &PgPool, kind: EntryKind) -> Result<usize, sqlx::Error> {
    let written: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM redaction_register_outbox
         WHERE kind = $1 AND written_at IS NOT NULL",
    )
    .bind(kind.as_str())
    .fetch_one(db)
    .await?;
    Ok(usize::try_from(written).unwrap_or(usize::MAX))
}

async fn identity_left_by_interrupted_init(
    register: &RedactionRegister,
) -> Result<Option<Uuid>, InitRegisterError> {
    if !register.holds_objects().await? {
        return Ok(None);
    }
    let identity = register.read_identity().await?;
    if identity.is_none() || !register.list_entries().await?.is_empty() {
        return Err(InitRegisterError::LocationNotEmpty);
    }
    Ok(identity)
}

async fn holds_content(
    connection: &mut sqlx::PgConnection,
    actor: Option<IdentityId>,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM articles)
             OR EXISTS (SELECT 1 FROM media)
             OR EXISTS (SELECT 1 FROM profile_documents)
             OR (SELECT count(*) FROM users
                 WHERE verification_deadline IS NULL AND ($1::uuid IS NULL OR id <> $1))
                > CASE WHEN $1::uuid IS NULL THEN 1 ELSE 0 END",
    )
    .bind(actor)
    .fetch_one(connection)
    .await
}
