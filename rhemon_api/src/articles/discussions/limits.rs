// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use super::repository::CommentUsage;

pub(super) const SHORT_WINDOW: Duration = Duration::from_secs(10 * 60);
pub(super) const LONG_WINDOW: Duration = Duration::from_secs(24 * 60 * 60);
const COMMENTS_PER_SHORT_WINDOW: i64 = 10;
const COMMENTS_PER_LONG_WINDOW: i64 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the account has written too many comments, try again later")]
pub(super) struct CommentLimitExceeded {
    pub(super) retry_after: Duration,
}

pub(super) fn check_comment_usage(usage: &CommentUsage) -> Result<(), CommentLimitExceeded> {
    if usage.long_count >= COMMENTS_PER_LONG_WINDOW {
        return Err(exceeded(usage.long_reset_seconds, LONG_WINDOW));
    }
    if usage.short_count >= COMMENTS_PER_SHORT_WINDOW {
        return Err(exceeded(usage.short_reset_seconds, SHORT_WINDOW));
    }
    Ok(())
}

fn exceeded(reset_seconds: Option<f64>, window: Duration) -> CommentLimitExceeded {
    let retry_after = reset_seconds
        .and_then(|seconds| Duration::try_from_secs_f64(seconds.max(0.0)).ok())
        .unwrap_or(window);
    CommentLimitExceeded { retry_after }
}
