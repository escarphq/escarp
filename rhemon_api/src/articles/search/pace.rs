// SPDX-License-Identifier: AGPL-3.0-only

use std::time::{Duration, Instant};

const LONGEST_PAUSE: Duration = Duration::from_secs(10);

pub(super) async fn pause_as_long_as_since(started: Instant) {
    tokio::time::sleep(started.elapsed().min(LONGEST_PAUSE)).await;
}
