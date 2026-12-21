// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use axum::body::Bytes;

use sqlx::PgPool;
use tokio::time::{Instant, timeout_at};
use uuid::Uuid;

use super::{
    entry::{Entry, build_comment_removal_entry, build_media_removal_entry, build_redaction_entry},
    store::{EntryKind, EntryRef, EntryWrite, RedactionRegister, RegisterError},
};

const DELIVERY_LEASE: Duration = Duration::from_secs(120);
const REQUEST_DELIVERY_BUDGET: Duration = Duration::from_secs(10);
const WORKER_BATCH_BUDGET: Duration = Duration::from_secs(60);
const _: () = assert!(WORKER_BATCH_BUDGET.as_secs() < DELIVERY_LEASE.as_secs());
const BATCH_SIZE: i64 = 50;
const RETRY_STEP: Duration = Duration::from_secs(30);
const MAX_RETRY_DELAY: Duration = Duration::from_secs(15 * 60);
const CONFLICT_RETRY_DELAY: Duration = Duration::from_secs(60 * 60);
const IDLE_POLL_INTERVAL: Duration = Duration::from_secs(10);

#[derive(Debug, thiserror::Error)]
pub enum DeliveryError {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(sqlx::FromRow)]
struct Claim {
    entry_id: Uuid,
    kind: String,
    attempts: i32,
    body: Option<Vec<u8>>,
}

enum Outcome {
    Written,
    Retry(Duration),
}

pub async fn run_redaction_register_delivery(
    db: PgPool,
    register: std::sync::Arc<RedactionRegister>,
) {
    loop {
        match deliver_due_entries(&db, &register).await {
            Ok(delivered) if delivered > 0 => {}
            Ok(_) => tokio::time::sleep(IDLE_POLL_INTERVAL).await,
            Err(error) => {
                tracing::error!(%error, "takedown register delivery failed");
                tokio::time::sleep(IDLE_POLL_INTERVAL).await;
            }
        }
    }
}

pub async fn deliver_due_entries(
    db: &PgPool,
    register: &RedactionRegister,
) -> Result<usize, DeliveryError> {
    deliver(db, register, None, WORKER_BATCH_BUDGET).await
}

pub async fn deliver_entries(
    db: &PgPool,
    register: &RedactionRegister,
    entries: &[Uuid],
) -> Result<usize, DeliveryError> {
    deliver(db, register, Some(entries), REQUEST_DELIVERY_BUDGET).await
}

async fn deliver(
    db: &PgPool,
    register: &RedactionRegister,
    only: Option<&[Uuid]>,
    budget: Duration,
) -> Result<usize, DeliveryError> {
    let claims = claim_entries(db, only).await?;
    let deadline = Instant::now() + budget;
    let mut written = 0;
    for claim in &claims {
        let outcome = match timeout_at(deadline, write_claim(db, register, claim)).await {
            Ok(outcome) => outcome,
            Err(_) => {
                tracing::warn!(
                    entry_id = %claim.entry_id,
                    "takedown register delivery exceeded its time budget"
                );
                Outcome::Retry(backoff(claim.attempts))
            }
        };
        match outcome {
            Outcome::Written => {
                if complete(db, claim).await? {
                    written += 1;
                }
            }
            Outcome::Retry(delay) => reschedule(db, claim, delay).await?,
        }
    }
    Ok(written)
}

async fn claim_entries(db: &PgPool, only: Option<&[Uuid]>) -> Result<Vec<Claim>, sqlx::Error> {
    sqlx::query_as(
        "UPDATE redaction_register_outbox
         SET attempts = attempts + 1, available_at = now() + make_interval(secs => $1)
         WHERE (kind, entry_id) IN (
             SELECT kind, entry_id FROM redaction_register_outbox
             WHERE written_at IS NULL AND available_at <= now()
               AND ($2::uuid[] IS NULL OR entry_id = ANY($2))
             ORDER BY available_at, entry_id
             LIMIT $3
             FOR UPDATE SKIP LOCKED
         )
         RETURNING entry_id, kind, attempts, body",
    )
    .bind(DELIVERY_LEASE.as_secs_f64())
    .bind(only)
    .bind(BATCH_SIZE)
    .fetch_all(db)
    .await
}

fn backoff(attempts: i32) -> Duration {
    let steps = u32::try_from(attempts.max(1)).unwrap_or(u32::MAX);
    (RETRY_STEP * steps).min(MAX_RETRY_DELAY)
}

async fn write_claim(db: &PgPool, register: &RedactionRegister, claim: &Claim) -> Outcome {
    let retry = Outcome::Retry(backoff(claim.attempts));
    let Some(kind) = EntryKind::parse(&claim.kind) else {
        tracing::error!(entry_id = %claim.entry_id, "register entry has an unknown kind");
        return retry;
    };
    let body = match load_body(db, claim).await {
        Ok(Some(body)) => Bytes::from(body),
        Ok(None) => {
            tracing::error!(entry_id = %claim.entry_id, kind = %claim.kind, "register entry has no source row");
            return retry;
        }
        Err(error) => {
            tracing::error!(entry_id = %claim.entry_id, %error, "failed to build a register entry");
            return retry;
        }
    };
    let reference = EntryRef {
        kind,
        id: claim.entry_id,
    };
    match register.put_entry(reference, body).await {
        Ok(EntryWrite::Written | EntryWrite::Identical) => Outcome::Written,
        Ok(EntryWrite::Different) => match holds_removal(register, reference).await {
            Ok(true) => Outcome::Written,
            Ok(false) => {
                tracing::error!(
                    entry_id = %claim.entry_id,
                    "the takedown register holds a different object for this entry"
                );
                Outcome::Retry(CONFLICT_RETRY_DELAY)
            }
            Err(error) => {
                log_register_error(claim.entry_id, &error);
                retry
            }
        },
        Err(error) => {
            log_register_error(claim.entry_id, &error);
            retry
        }
    }
}

async fn holds_removal(
    register: &RedactionRegister,
    reference: EntryRef,
) -> Result<bool, RegisterError> {
    if reference.kind != EntryKind::MediaRemoval {
        return Ok(false);
    }
    let stored = register.read_entry(reference).await?;
    Ok(stored.is_some_and(|bytes| Entry::parse(reference, &bytes).is_ok()))
}

async fn load_body(db: &PgPool, claim: &Claim) -> Result<Option<Vec<u8>>, sqlx::Error> {
    if let Some(body) = &claim.body {
        return Ok(Some(body.clone()));
    }
    let Some(entry) = build_entry(db, claim).await? else {
        return Ok(None);
    };
    let built = entry
        .to_bytes()
        .map_err(|error| sqlx::Error::Encode(Box::new(error)))?
        .to_vec();
    sqlx::query_scalar(
        "UPDATE redaction_register_outbox SET body = COALESCE(body, $3)
         WHERE kind = $1 AND entry_id = $2
         RETURNING body",
    )
    .bind(&claim.kind)
    .bind(claim.entry_id)
    .bind(built)
    .fetch_optional(db)
    .await
}

fn log_register_error(entry_id: Uuid, error: &RegisterError) {
    tracing::warn!(%entry_id, %error, "failed to write a takedown register entry");
}

async fn build_entry(db: &PgPool, claim: &Claim) -> Result<Option<Entry>, sqlx::Error> {
    let mut connection = db.acquire().await?;
    match EntryKind::parse(&claim.kind) {
        Some(EntryKind::Redaction) => build_redaction_entry(&mut connection, claim.entry_id).await,
        Some(EntryKind::MediaRemoval) => {
            build_media_removal_entry(&mut connection, claim.entry_id).await
        }
        Some(EntryKind::CommentRemoval) => {
            build_comment_removal_entry(&mut connection, claim.entry_id).await
        }
        None => Ok(None),
    }
}

async fn complete(db: &PgPool, claim: &Claim) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE redaction_register_outbox SET written_at = now()
         WHERE kind = $3 AND entry_id = $1 AND attempts = $2 AND written_at IS NULL",
    )
    .bind(claim.entry_id)
    .bind(claim.attempts)
    .bind(&claim.kind)
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

async fn reschedule(db: &PgPool, claim: &Claim, delay: Duration) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE redaction_register_outbox
         SET available_at = now() + make_interval(secs => $3)
         WHERE kind = $4 AND entry_id = $1 AND attempts = $2 AND written_at IS NULL",
    )
    .bind(claim.entry_id)
    .bind(claim.attempts)
    .bind(delay.as_secs_f64())
    .bind(&claim.kind)
    .execute(db)
    .await?;
    Ok(())
}
