// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::PgConnection;

use super::repository::{self, AddressUsage};
use crate::{accounts::IdentityId, articles::ArticleId};

pub const ADDRESS_CHANGES_PER_ACCOUNT: u32 = 30;
pub const ADDRESS_CLAIMS_PER_ARTICLE: u32 = 5;
const ADDRESS_LIMIT_WINDOW: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddressLimitExceeded {
    pub retry_after: Duration,
}

pub(super) async fn check_account_changes(
    connection: &mut PgConnection,
    account: IdentityId,
) -> Result<Result<(), AddressLimitExceeded>, sqlx::Error> {
    let usage =
        repository::find_changes_of_account(connection, account, ADDRESS_LIMIT_WINDOW).await?;
    Ok(check_usage(&usage, ADDRESS_CHANGES_PER_ACCOUNT))
}

pub(super) async fn check_article_claims(
    connection: &mut PgConnection,
    article: ArticleId,
) -> Result<Result<(), AddressLimitExceeded>, sqlx::Error> {
    let usage =
        repository::find_claims_of_article(connection, article, ADDRESS_LIMIT_WINDOW).await?;
    Ok(check_usage(&usage, ADDRESS_CLAIMS_PER_ARTICLE))
}

fn check_usage(usage: &AddressUsage, limit: u32) -> Result<(), AddressLimitExceeded> {
    if usage.count < i64::from(limit) {
        return Ok(());
    }
    let retry_after = usage
        .reset_seconds
        .and_then(|seconds| Duration::try_from_secs_f64(seconds.max(0.0)).ok())
        .unwrap_or(ADDRESS_LIMIT_WINDOW);
    Err(AddressLimitExceeded { retry_after })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_usage_at_the_limit_until_the_oldest_entry_expires() {
        let usage = |count| AddressUsage {
            count,
            reset_seconds: Some(90.0),
        };

        assert!(check_usage(&usage(4), 5).is_ok());
        assert_eq!(
            check_usage(&usage(5), 5),
            Err(AddressLimitExceeded {
                retry_after: Duration::from_secs(90)
            })
        );
    }
}
