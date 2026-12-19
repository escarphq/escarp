// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::PgPool;

use super::{repository, service::REQUEST_VALIDITY};

const CLEANUP_BATCH_SIZE: u32 = 100;
const MAX_CLEANUP_BATCHES_PER_RUN: u32 = 50;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PasswordResetCleanup {
    pub tokens: u64,
    pub requests: u64,
    pub deliveries: u64,
}

pub async fn clean_up_password_resets(
    pool: &PgPool,
    delivery_retention: Duration,
) -> Result<PasswordResetCleanup, sqlx::Error> {
    let batch_size = i64::from(CLEANUP_BATCH_SIZE);
    let full_batch = u64::from(CLEANUP_BATCH_SIZE);
    let mut cleanup = PasswordResetCleanup::default();
    for _ in 0..MAX_CLEANUP_BATCHES_PER_RUN {
        let tokens = repository::delete_expired_password_reset_tokens(pool, batch_size).await?;
        let requests =
            repository::delete_expired_password_reset_requests(pool, REQUEST_VALIDITY, batch_size)
                .await?;
        let deliveries =
            repository::delete_old_password_reset_deliveries(pool, delivery_retention, batch_size)
                .await?;

        cleanup.tokens += tokens;
        cleanup.requests += requests;
        cleanup.deliveries += deliveries;
        if tokens < full_batch && requests < full_batch && deliveries < full_batch {
            break;
        }
    }
    Ok(cleanup)
}

pub async fn run_password_reset_cleanup(
    pool: PgPool,
    interval: Duration,
    delivery_retention: Duration,
) {
    let mut ticks = tokio::time::interval(interval);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        ticks.tick().await;
        match clean_up_password_resets(&pool, delivery_retention).await {
            Ok(cleanup) if cleanup != PasswordResetCleanup::default() => tracing::info!(
                tokens = cleanup.tokens,
                requests = cleanup.requests,
                deliveries = cleanup.deliveries,
                "cleaned up expired password resets"
            ),
            Ok(_) => {}
            Err(error) => tracing::error!(%error, "password reset cleanup failed"),
        }
    }
}
