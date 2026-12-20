// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::PgConnection;

use super::repository;
use crate::accounts::IdentityId;

pub const TRANSLATION_LINK_CHANGES_PER_ACCOUNT: u32 = 30;
const TRANSLATION_LINK_LIMIT_WINDOW: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TranslationLinkLimitExceeded {
    pub retry_after: Duration,
}

pub(super) async fn check_link_changes(
    connection: &mut PgConnection,
    account: IdentityId,
) -> Result<Result<(), TranslationLinkLimitExceeded>, sqlx::Error> {
    let usage = repository::find_link_changes_of_account(
        connection,
        account,
        TRANSLATION_LINK_LIMIT_WINDOW,
    )
    .await?;
    if usage.count < i64::from(TRANSLATION_LINK_CHANGES_PER_ACCOUNT) {
        return Ok(Ok(()));
    }
    let retry_after = usage
        .reset_seconds
        .and_then(|seconds| Duration::try_from_secs_f64(seconds.max(0.0)).ok())
        .unwrap_or(TRANSLATION_LINK_LIMIT_WINDOW);
    Ok(Err(TranslationLinkLimitExceeded { retry_after }))
}
