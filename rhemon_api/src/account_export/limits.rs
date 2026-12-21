// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    collections::HashSet,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use crate::{accounts::IdentityId, error::ApiError, rate_limit::RateLimiter};

const EXPORTS_PER_ACCOUNT: u32 = 5;
const EXPORT_WINDOW: Duration = Duration::from_secs(3600);
const MAX_RUNNING_EXPORTS: usize = 4;
const BUSY_RETRY_AFTER: Duration = Duration::from_secs(30);

pub(crate) struct AccountExports {
    limiter: RateLimiter<IdentityId>,
    running: Arc<Mutex<HashSet<IdentityId>>>,
}

#[must_use]
pub(super) struct RunningExport {
    running: Arc<Mutex<HashSet<IdentityId>>>,
    account: IdentityId,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub(super) enum BeginExportError {
    #[error("too many exports are running")]
    Busy,
    #[error("too many exports for this account")]
    RateLimited { retry_after: Duration },
}

impl From<BeginExportError> for ApiError {
    fn from(error: BeginExportError) -> Self {
        match error {
            BeginExportError::Busy => Self::ServiceBusy {
                retry_after: BUSY_RETRY_AFTER,
            },
            BeginExportError::RateLimited { retry_after } => Self::RateLimited { retry_after },
        }
    }
}

impl Default for AccountExports {
    fn default() -> Self {
        Self {
            limiter: RateLimiter::new(EXPORTS_PER_ACCOUNT, EXPORT_WINDOW),
            running: Arc::default(),
        }
    }
}

impl AccountExports {
    pub(super) fn begin(&self, account: IdentityId) -> Result<RunningExport, BeginExportError> {
        let export = self.occupy_slot(account).ok_or(BeginExportError::Busy)?;
        self.limiter
            .record_key(account)
            .map_err(|limited| BeginExportError::RateLimited {
                retry_after: limited.retry_after,
            })?;
        Ok(export)
    }

    fn occupy_slot(&self, account: IdentityId) -> Option<RunningExport> {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        if running.len() >= MAX_RUNNING_EXPORTS || !running.insert(account) {
            return None;
        }
        Some(RunningExport {
            running: Arc::clone(&self.running),
            account,
        })
    }
}

impl Drop for RunningExport {
    fn drop(&mut self) {
        self.running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.account);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_a_bounded_number_of_exports_and_one_per_account() {
        let exports = AccountExports::default();
        let first = IdentityId::generate();
        let mut running = vec![exports.begin(first).unwrap()];

        assert_eq!(exports.begin(first).err(), Some(BeginExportError::Busy));
        while running.len() < MAX_RUNNING_EXPORTS {
            running.push(exports.begin(IdentityId::generate()).unwrap());
        }
        assert_eq!(
            exports.begin(IdentityId::generate()).err(),
            Some(BeginExportError::Busy)
        );

        running.pop();
        assert!(exports.begin(IdentityId::generate()).is_ok());
    }

    #[test]
    fn rejected_exports_do_not_use_up_the_hourly_limit() {
        let exports = AccountExports::default();
        let account = IdentityId::generate();
        let running = exports.begin(account).unwrap();
        for _ in 0..EXPORTS_PER_ACCOUNT {
            assert!(exports.begin(account).is_err());
        }
        drop(running);

        for _ in 1..EXPORTS_PER_ACCOUNT {
            assert!(exports.begin(account).is_ok());
        }
        assert!(matches!(
            exports.begin(account),
            Err(BeginExportError::RateLimited { .. })
        ));
    }
}
