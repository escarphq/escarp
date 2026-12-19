// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use tokio::sync::Notify;

pub(super) const DELIVERY_LEASE: Duration = Duration::from_secs(5 * 60);
const POLL_INTERVAL: Duration = Duration::from_secs(10);

pub(super) fn retry_delay(delays: &[Duration], attempt: i32) -> Option<Duration> {
    let previous_attempts = usize::try_from(attempt).ok()?.checked_sub(1)?;
    delays.get(previous_attempts).copied()
}

pub(super) async fn wait_for_requests(wake: &Notify) {
    tokio::select! {
        () = wake.notified() => {}
        () = tokio::time::sleep(POLL_INTERVAL) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_once_per_delay() {
        let delays = [Duration::from_secs(1), Duration::from_secs(2)];

        assert_eq!(retry_delay(&delays, 0), None);
        assert_eq!(retry_delay(&delays, 1), Some(Duration::from_secs(1)));
        assert_eq!(retry_delay(&delays, 2), Some(Duration::from_secs(2)));
        assert_eq!(retry_delay(&delays, 3), None);
    }
}
