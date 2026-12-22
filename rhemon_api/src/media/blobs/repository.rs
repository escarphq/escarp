// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::{PgConnection, PgExecutor, PgPool};

use super::{BlobGeneration, BlobKey, collection::STUCK_AFTER_ATTEMPTS};
use crate::{
    media::Checksum,
    queues::{QueueBacklog, queue_backlog_columns},
};

#[derive(sqlx::FromRow)]
struct BlobKeyRow {
    sha256: Vec<u8>,
    generation: BlobGeneration,
}

#[derive(sqlx::FromRow)]
struct ClaimedDeletionRow {
    #[sqlx(flatten)]
    key: BlobKeyRow,
    byte_size: i64,
    attempts: i32,
}

pub(super) struct ClaimedDeletion {
    pub(super) key: BlobKey,
    pub(super) byte_size: u64,
    pub(super) attempts: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DeletionStage {
    FirstAttempt,
    Retry,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct RetryBackoff {
    pub(super) initial: Duration,
    pub(super) maximum: Duration,
}

#[derive(sqlx::FromRow)]
pub(super) struct StuckDeletionSummary {
    pub(super) blobs: i64,
    pub(super) bytes: i64,
    pub(super) oldest_age_seconds: i64,
    pub(super) failures: Vec<String>,
}

pub(in crate::media) async fn register_blobs(
    executor: impl PgExecutor<'_>,
    blobs: &[(Checksum, u64)],
) -> Result<Vec<BlobKey>, sqlx::Error> {
    let mut blobs = blobs.to_vec();
    blobs.sort_unstable();
    blobs.dedup_by_key(|(checksum, _)| *checksum);
    let checksums: Vec<&[u8]> = blobs
        .iter()
        .map(|(checksum, _)| checksum.as_bytes().as_slice())
        .collect();
    let sizes: Vec<i64> = blobs
        .iter()
        .map(|(_, size)| i64::try_from(*size).unwrap_or(i64::MAX))
        .collect();
    let generations: Vec<BlobGeneration> =
        blobs.iter().map(|_| BlobGeneration::generate()).collect();
    let rows: Vec<BlobKeyRow> = sqlx::query_as(
        "INSERT INTO media_blobs (sha256, byte_size, generation)
         SELECT * FROM unnest($1::BYTEA[], $2::BIGINT[], $3::UUID[])
         ON CONFLICT (sha256) DO UPDATE SET registered_at = now()
         RETURNING sha256, generation",
    )
    .bind(checksums)
    .bind(sizes)
    .bind(generations)
    .fetch_all(executor)
    .await?;
    Ok(rows.into_iter().filter_map(key_from_row).collect())
}

pub(in crate::media) async fn lock_current_blobs(
    connection: &mut PgConnection,
    expected: &[BlobKey],
) -> Result<bool, sqlx::Error> {
    let checksums: Vec<&[u8]> = expected
        .iter()
        .map(|key| key.checksum.as_bytes().as_slice())
        .collect();
    let rows: Vec<BlobKeyRow> = sqlx::query_as(
        "SELECT sha256, generation FROM media_blobs
         WHERE sha256 = ANY($1)
         ORDER BY sha256
         FOR KEY SHARE",
    )
    .bind(checksums)
    .fetch_all(connection)
    .await?;
    let current: Vec<BlobKey> = rows.into_iter().filter_map(key_from_row).collect();
    Ok(expected.iter().all(|key| current.contains(key)))
}

pub(super) async fn limit_statement_duration(
    connection: &mut PgConnection,
    limit: Duration,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT set_config('statement_timeout', $1, true)")
        .bind(limit.as_millis().to_string())
        .execute(connection)
        .await?;
    Ok(())
}

pub(super) async fn lock_collectable_blobs(
    connection: &mut PgConnection,
    grace_period: Duration,
    limit: i64,
) -> Result<Vec<Vec<u8>>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT sha256 FROM media_blobs
         WHERE registered_at < now() - make_interval(secs => $1)
           AND NOT EXISTS (SELECT 1 FROM media WHERE media.sha256 = media_blobs.sha256)
           AND NOT EXISTS (
               SELECT 1 FROM media_variants WHERE media_variants.sha256 = media_blobs.sha256
           )
         ORDER BY registered_at
         LIMIT $2
         FOR UPDATE SKIP LOCKED",
    )
    .bind(grace_period.as_secs_f64())
    .bind(limit)
    .fetch_all(connection)
    .await
}

pub(super) async fn retire_blobs(
    connection: &mut PgConnection,
    candidates: &[Vec<u8>],
    quarantine: Duration,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        "WITH retired AS (
             DELETE FROM media_blobs
             WHERE sha256 = ANY($1)
               AND NOT EXISTS (SELECT 1 FROM media WHERE media.sha256 = media_blobs.sha256)
               AND NOT EXISTS (
                   SELECT 1 FROM media_variants
                   WHERE media_variants.sha256 = media_blobs.sha256
               )
             RETURNING sha256, generation, byte_size
         )
         INSERT INTO media_blob_deletions (sha256, generation, byte_size, next_attempt_at)
         SELECT sha256, generation, byte_size, now() + make_interval(secs => $2) FROM retired",
    )
    .bind(candidates)
    .bind(quarantine.as_secs_f64())
    .execute(connection)
    .await?;
    Ok(result.rows_affected())
}

pub(super) async fn claim_deletions(
    db: &PgPool,
    stage: DeletionStage,
    backoff: RetryBackoff,
    limit: i64,
) -> Result<Vec<ClaimedDeletion>, sqlx::Error> {
    let rows: Vec<ClaimedDeletionRow> = sqlx::query_as(
        "WITH due AS MATERIALIZED (
             SELECT sha256, generation FROM media_blob_deletions
             WHERE next_attempt_at <= now() AND (attempts = 0) = $1
             ORDER BY next_attempt_at
             LIMIT $2
             FOR UPDATE SKIP LOCKED
         )
         UPDATE media_blob_deletions AS deletion
         SET attempts = attempts + 1,
             next_attempt_at = now()
                 + make_interval(secs => LEAST($3 * power(2, LEAST(attempts, 30)), $4))
         FROM due
         WHERE deletion.sha256 = due.sha256 AND deletion.generation = due.generation
         RETURNING deletion.sha256, deletion.generation, deletion.byte_size, deletion.attempts",
    )
    .bind(stage == DeletionStage::FirstAttempt)
    .bind(limit)
    .bind(backoff.initial.as_secs_f64())
    .bind(backoff.maximum.as_secs_f64())
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            Some(ClaimedDeletion {
                key: key_from_row(row.key)?,
                byte_size: u64::try_from(row.byte_size).ok()?,
                attempts: row.attempts,
            })
        })
        .collect())
}

pub(super) async fn complete_deletion(db: &PgPool, key: BlobKey) -> Result<bool, sqlx::Error> {
    let result =
        sqlx::query("DELETE FROM media_blob_deletions WHERE sha256 = $1 AND generation = $2")
            .bind(key.checksum.as_bytes().as_slice())
            .bind(key.generation)
            .execute(db)
            .await?;
    Ok(result.rows_affected() == 1)
}

pub(super) async fn record_deletion_failure(
    db: &PgPool,
    key: BlobKey,
    failure: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE media_blob_deletions SET last_failure = $3
         WHERE sha256 = $1 AND generation = $2",
    )
    .bind(key.checksum.as_bytes().as_slice())
    .bind(key.generation)
    .bind(failure)
    .execute(db)
    .await?;
    Ok(())
}

pub(super) async fn summarize_stuck_deletions(
    db: &PgPool,
    min_attempts: i32,
) -> Result<StuckDeletionSummary, sqlx::Error> {
    sqlx::query_as(
        "SELECT count(*) AS blobs,
                COALESCE(sum(byte_size), 0)::BIGINT AS bytes,
                COALESCE(extract(epoch FROM now() - min(retired_at)), 0)::BIGINT
                    AS oldest_age_seconds,
                COALESCE(
                    array_agg(DISTINCT last_failure) FILTER (WHERE last_failure IS NOT NULL),
                    '{}'
                ) AS failures
         FROM media_blob_deletions
         WHERE attempts >= $1",
    )
    .bind(min_attempts)
    .fetch_one(db)
    .await
}

fn key_from_row(row: BlobKeyRow) -> Option<BlobKey> {
    Some(BlobKey {
        checksum: Checksum::from_slice(&row.sha256)?,
        generation: row.generation,
    })
}

pub(crate) async fn media_deletion_backlog(db: &PgPool) -> Result<QueueBacklog, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        queue_backlog_columns!("next_attempt_at"),
        " FROM media_blob_deletions WHERE attempts > 0 OR next_attempt_at <= now()"
    ))
    .bind(STUCK_AFTER_ATTEMPTS)
    .fetch_one(db)
    .await
}
