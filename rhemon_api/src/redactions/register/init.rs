// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use super::store::{EntryWrite, RedactionRegister, RegisterError};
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
    #[error("the register identity object could not be created")]
    IdentityNotCreated,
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

pub async fn init_redaction_register(
    db: &PgPool,
    register: Option<&RedactionRegister>,
    actor_username: Option<&str>,
) -> Result<Uuid, InitRegisterError> {
    let register = register.ok_or(InitRegisterError::NotConfigured)?;
    let actor = match actor_username {
        Some(username) => Some(resolve_actor(db, username).await?),
        None => None,
    };
    if register.holds_objects().await? {
        return Err(InitRegisterError::LocationNotEmpty);
    }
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
    let register_id = Uuid::now_v7();
    sqlx::query("INSERT INTO redaction_register_identity (register_id) VALUES ($1)")
        .bind(register_id)
        .execute(&mut *transaction)
        .await?;
    record_audit_event(
        &mut transaction,
        AuditEvent {
            actor,
            action: "redaction_register.initialized",
            target_type: "redaction_register",
            target_id: register_id,
            details: json!({ "source": "command_line" }),
        },
    )
    .await?;
    if register.put_identity(register_id).await? != EntryWrite::Written {
        return Err(InitRegisterError::IdentityNotCreated);
    }
    transaction.commit().await?;
    Ok(register_id)
}
