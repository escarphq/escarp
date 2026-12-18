// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::PgPool;

use super::repository;

const CLEANUP_BATCH_SIZE: u32 = 100;
const MAX_CLEANUP_BATCHES_PER_RUN: u32 = 50;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RegistrationCleanup {
    pub registrations: u64,
    pub tokens: u64,
    pub deliveries: u64,
}

// Each batch is a separate statement, so cleanup never holds locks for long.
// Delivery records are kept for `delivery_retention` because delivery limits
// count them.
pub async fn clean_up_registrations(
    pool: &PgPool,
    delivery_retention: Duration,
) -> Result<RegistrationCleanup, sqlx::Error> {
    let batch_size = i64::from(CLEANUP_BATCH_SIZE);
    let mut cleanup = RegistrationCleanup::default();
    for _ in 0..MAX_CLEANUP_BATCHES_PER_RUN {
        let registrations = repository::delete_expired_registrations(pool, batch_size).await?;
        let tokens = repository::delete_expired_email_verification_tokens(pool, batch_size).await?;
        let deliveries = repository::delete_old_email_verification_deliveries(
            pool,
            delivery_retention,
            batch_size,
        )
        .await?;

        cleanup.registrations += registrations;
        cleanup.tokens += tokens;
        cleanup.deliveries += deliveries;

        let full_batch = u64::from(CLEANUP_BATCH_SIZE);
        if registrations < full_batch && tokens < full_batch && deliveries < full_batch {
            break;
        }
    }
    Ok(cleanup)
}

pub async fn run_registration_cleanup(
    pool: PgPool,
    interval: Duration,
    delivery_retention: Duration,
) {
    let mut ticks = tokio::time::interval(interval);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        ticks.tick().await;
        match clean_up_registrations(&pool, delivery_retention).await {
            Ok(cleanup) if cleanup != RegistrationCleanup::default() => tracing::info!(
                registrations = cleanup.registrations,
                tokens = cleanup.tokens,
                deliveries = cleanup.deliveries,
                "cleaned up expired registrations"
            ),
            Ok(_) => {}
            Err(error) => tracing::error!(%error, "registration cleanup failed"),
        }
    }
}
