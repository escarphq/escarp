// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::PgConnection;

use super::repository::{self, TextKindUsage};
use crate::{accounts::IdentityId, articles::ArticleId};

pub const TEXT_KIND_CHANGES_PER_ACCOUNT: u32 = 30;
pub const TEXT_KIND_CHANGES_PER_ARTICLE: u32 = 5;
const TEXT_KIND_LIMIT_WINDOW: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextKindLimitExceeded {
    pub retry_after: Duration,
}

pub(super) async fn check_account_changes(
    connection: &mut PgConnection,
    account: IdentityId,
) -> Result<Result<(), TextKindLimitExceeded>, sqlx::Error> {
    let usage =
        repository::find_changes_of_account(connection, account, TEXT_KIND_LIMIT_WINDOW).await?;
    Ok(check_usage(&usage, TEXT_KIND_CHANGES_PER_ACCOUNT))
}

pub(super) async fn check_article_changes(
    connection: &mut PgConnection,
    article: ArticleId,
) -> Result<Result<(), TextKindLimitExceeded>, sqlx::Error> {
    let usage =
        repository::find_changes_of_article(connection, article, TEXT_KIND_LIMIT_WINDOW).await?;
    Ok(check_usage(&usage, TEXT_KIND_CHANGES_PER_ARTICLE))
}

fn check_usage(usage: &TextKindUsage, limit: u32) -> Result<(), TextKindLimitExceeded> {
    if usage.count < i64::from(limit) {
        return Ok(());
    }
    let retry_after = usage
        .reset_seconds
        .and_then(|seconds| Duration::try_from_secs_f64(seconds.max(0.0)).ok())
        .unwrap_or(TEXT_KIND_LIMIT_WINDOW);
    Err(TextKindLimitExceeded { retry_after })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_usage_at_the_limit_until_the_oldest_entry_expires() {
        let usage = |count| TextKindUsage {
            count,
            reset_seconds: Some(90.0),
        };

        assert!(check_usage(&usage(4), 5).is_ok());
        assert_eq!(
            check_usage(&usage(5), 5),
            Err(TextKindLimitExceeded {
                retry_after: Duration::from_secs(90)
            })
        );
    }
}
