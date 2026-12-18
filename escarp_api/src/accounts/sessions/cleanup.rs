// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::PgPool;

use super::repository;

const CLEANUP_BATCH_SIZE: u32 = 500;
const MAX_CLEANUP_BATCHES_PER_RUN: u32 = 20;

pub async fn clean_up_expired_sessions(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let mut deleted = 0;
    for _ in 0..MAX_CLEANUP_BATCHES_PER_RUN {
        let batch =
            repository::delete_expired_sessions(pool, i64::from(CLEANUP_BATCH_SIZE)).await?;
        deleted += batch;
        if batch < u64::from(CLEANUP_BATCH_SIZE) {
            break;
        }
    }
    Ok(deleted)
}

pub async fn run_session_cleanup(pool: PgPool, interval: Duration) {
    let mut ticks = tokio::time::interval(interval);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        ticks.tick().await;
        match clean_up_expired_sessions(&pool).await {
            Ok(0) => {}
            Ok(sessions) => tracing::info!(sessions, "cleaned up expired sessions"),
            Err(error) => tracing::error!(%error, "session cleanup failed"),
        }
    }
}
