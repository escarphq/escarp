// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use sqlx::PgPool;

use super::{check::compare_redaction_register, store::RedactionRegister};

const RECHECK_INTERVAL: Duration = Duration::from_secs(60);
const CONFIRMATION_DELAY: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Default)]
pub struct RegisterMismatch(Arc<AtomicBool>);

impl RegisterMismatch {
    pub fn is_set(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    pub(crate) fn set(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

pub async fn stop_after_grace(grace: Duration, stop: impl FnOnce()) {
    tokio::time::sleep(grace).await;
    tracing::error!("the server did not shut down in time; ending the process");
    stop();
}

pub async fn watch_redaction_register(
    db: PgPool,
    register: Arc<RedactionRegister>,
    mismatch: RegisterMismatch,
) {
    loop {
        tokio::time::sleep(RECHECK_INTERVAL).await;
        let Err(error) = compare_redaction_register(&db, &register).await else {
            continue;
        };
        if !error.is_mismatch() {
            tracing::warn!(%error, "the takedown register could not be compared");
            continue;
        }
        tokio::time::sleep(CONFIRMATION_DELAY).await;
        match compare_redaction_register(&db, &register).await {
            Err(error) if error.is_mismatch() => {
                tracing::error!(%error, "the takedown register no longer matches the database; stopping");
                mismatch.set();
                return;
            }
            Err(error) => tracing::warn!(%error, "the takedown register could not be compared"),
            Ok(()) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn stops_the_process_only_after_the_grace_period() {
        let stops = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&stops);
        let task = tokio::spawn(stop_after_grace(Duration::from_secs(30), move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }));

        tokio::time::sleep(Duration::from_secs(29)).await;
        assert_eq!(stops.load(Ordering::SeqCst), 0);
        task.await.unwrap();
        assert_eq!(stops.load(Ordering::SeqCst), 1);
    }
}
