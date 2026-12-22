// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::{PgConnection, PgExecutor};
use uuid::Uuid;

use super::{
    ConsentReason, ConsentStatus, LicenceReference,
    repository::{self, ConsentCounts},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the account must confirm the current licence before publishing")]
pub struct LicenceConsentRequired {
    pub reason: ConsentReason,
}

#[derive(Debug, thiserror::Error)]
pub enum LicenceConsentError {
    #[error(transparent)]
    Required(#[from] LicenceConsentRequired),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl ConsentCounts {
    fn missing_reason(&self) -> ConsentReason {
        if self.total > 0 {
            ConsentReason::TermsChanged
        } else {
            ConsentReason::Missing
        }
    }

    fn status(&self) -> ConsentStatus {
        if self.current > 0 {
            ConsentStatus::satisfied()
        } else {
            ConsentStatus::required(self.missing_reason())
        }
    }
}

pub async fn article_consent_status(
    executor: impl PgExecutor<'_>,
    account: Uuid,
    article: Uuid,
) -> Result<ConsentStatus, sqlx::Error> {
    let counts = repository::count_article_consents(executor, account, article).await?;
    Ok(counts.status())
}

pub async fn profile_consent_status(
    executor: impl PgExecutor<'_>,
    account: Uuid,
) -> Result<ConsentStatus, sqlx::Error> {
    let counts = repository::count_profile_consents(executor, account).await?;
    Ok(counts.status())
}

pub(crate) async fn has_current_consent(
    executor: impl PgExecutor<'_>,
    account: Uuid,
) -> Result<bool, sqlx::Error> {
    repository::has_current_consent(executor, account).await
}

pub(crate) async fn require_article_consent(
    connection: &mut PgConnection,
    account: Uuid,
    article: Uuid,
    revision: Uuid,
    requested: Option<&LicenceReference>,
) -> Result<(), LicenceConsentError> {
    reject_other_licence(requested)?;
    let counts = repository::count_article_consents(&mut *connection, account, article).await?;
    if counts.current == 0 {
        require_confirmation(&counts, requested)?;
        repository::insert_article_consent(connection, account, article, revision).await?;
    }
    Ok(())
}

pub(crate) async fn require_profile_consent(
    connection: &mut PgConnection,
    account: Uuid,
    requested: Option<&LicenceReference>,
) -> Result<(), LicenceConsentError> {
    reject_other_licence(requested)?;
    let counts = repository::count_profile_consents(&mut *connection, account).await?;
    if counts.current == 0 {
        require_confirmation(&counts, requested)?;
        repository::insert_profile_consent(connection, account).await?;
    }
    Ok(())
}

fn reject_other_licence(
    requested: Option<&LicenceReference>,
) -> Result<(), LicenceConsentRequired> {
    match requested {
        Some(licence) if !licence.is_current() => Err(LicenceConsentRequired {
            reason: ConsentReason::TermsChanged,
        }),
        _ => Ok(()),
    }
}

fn require_confirmation(
    counts: &ConsentCounts,
    requested: Option<&LicenceReference>,
) -> Result<(), LicenceConsentRequired> {
    if requested.is_some() {
        return Ok(());
    }
    Err(LicenceConsentRequired {
        reason: counts.missing_reason(),
    })
}
