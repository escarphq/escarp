// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::json;
use sqlx::{PgConnection, PgExecutor};

use super::repository;
use crate::{
    accounts::IdentityId,
    error::{ApiError, ErrorDetails},
};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the account is restricted and cannot make changes")]
pub struct AccountRestricted {
    pub reason: String,
    pub expires_at: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum ContributionError {
    #[error(transparent)]
    Restricted(#[from] AccountRestricted),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<AccountRestricted> for ApiError {
    fn from(restricted: AccountRestricted) -> Self {
        let message = restricted.to_string();
        let mut details = ErrorDetails::new();
        details.insert("reason".to_owned(), json!(restricted.reason));
        details.insert("expires_at".to_owned(), json!(restricted.expires_at));
        Self::forbidden_with_details("account_restricted", message, details)
    }
}

impl From<ContributionError> for ApiError {
    fn from(error: ContributionError) -> Self {
        match error {
            ContributionError::Restricted(restricted) => restricted.into(),
            ContributionError::Database(error) => Self::internal(error),
        }
    }
}

pub(crate) async fn is_restricted(
    executor: impl PgExecutor<'_>,
    identity: IdentityId,
) -> Result<bool, sqlx::Error> {
    Ok(repository::find_active_restriction(executor, identity)
        .await?
        .is_some())
}

pub(crate) async fn require_unrestricted(
    transaction: &mut PgConnection,
    identity: IdentityId,
) -> Result<(), ContributionError> {
    repository::share_contributions_lock(&mut *transaction, identity).await?;
    reject_active_restriction(transaction, identity).await
}

pub(super) async fn reject_active_restriction(
    executor: impl PgExecutor<'_>,
    identity: IdentityId,
) -> Result<(), ContributionError> {
    match repository::find_active_restriction(executor, identity).await? {
        Some(restriction) => Err(AccountRestricted {
            reason: restriction.reason,
            expires_at: restriction.expires_at,
        }
        .into()),
        None => Ok(()),
    }
}
