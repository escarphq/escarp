// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::PgPool;

use super::repository;

const PUBLICATION_RECEIPT_RETENTION: Duration = Duration::from_secs(7 * 24 * 3600);
const CLEANUP_INTERVAL: Duration = Duration::from_secs(3600);
const CLEANUP_BATCH_SIZE: i64 = 500;
const MAX_CLEANUP_BATCHES_PER_RUN: u32 = 20;

pub async fn clean_up_publication_receipts(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let mut deleted = 0;
    for _ in 0..MAX_CLEANUP_BATCHES_PER_RUN {
        let articles = repository::delete_expired_publications(
            pool,
            PUBLICATION_RECEIPT_RETENTION,
            CLEANUP_BATCH_SIZE,
        )
        .await?;
        let profiles = repository::delete_expired_profile_publications(
            pool,
            PUBLICATION_RECEIPT_RETENTION,
            CLEANUP_BATCH_SIZE,
        )
        .await?;
        deleted += articles + profiles;
        if articles.max(profiles) < CLEANUP_BATCH_SIZE.unsigned_abs() {
            break;
        }
    }
    Ok(deleted)
}

pub async fn run_draft_cleanup(pool: PgPool) {
    let mut ticks = tokio::time::interval(CLEANUP_INTERVAL);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        ticks.tick().await;
        match clean_up_publication_receipts(&pool).await {
            Ok(0) => {}
            Ok(receipts) => tracing::info!(receipts, "cleaned up draft publication receipts"),
            Err(error) => tracing::error!(%error, "draft cleanup failed"),
        }
    }
}
