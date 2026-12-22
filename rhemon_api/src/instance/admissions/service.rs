// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    models::{
        AccountSelector, Admission, AdmissionFilter, AdmissionPage, AdmissionPageRequest,
        AdmissionSource, AdmissionSummary, PendingAccountPage,
    },
    repository,
};
use crate::{
    accounts::{IdentityId, Username, find_identity},
    instance::{InstanceAccess, read_settings},
    permissions::{AuthorityChange, Permission, RoleError, authorize, holds_permission},
};

const IDENTITY_TARGET: &str = "identity";
const ADMISSION_GRANTED: &str = "admission.granted";
const ADMISSION_WITHDRAWN: &str = "admission.withdrawn";
const BULK_ADMISSION_BATCH_SIZE: i64 = 500;

#[derive(Debug, thiserror::Error)]
pub enum AdmissionError {
    #[error("the account does not exist")]
    UnknownAccount,
    #[error("only accounts of people with a verified email address can be admitted")]
    AccountNotEligible,
    #[error("the account is not admitted")]
    NotAdmitted,
    #[error("an account cannot withdraw its own admission")]
    CannotWithdrawOwnAdmission,
    #[error("the account is not admitted to this private instance")]
    ActorNotAdmitted,
    #[error(transparent)]
    Authority(#[from] RoleError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl AdmissionError {
    pub fn leaves_no_administrator(&self) -> bool {
        matches!(self, Self::Authority(RoleError::LastAdministrator))
    }
}

pub(super) struct AdmissionGrant {
    pub(super) admission: Admission,
    pub(super) newly_admitted: bool,
}

async fn begin_change(
    pool: &PgPool,
    actor: Option<IdentityId>,
) -> Result<AuthorityChange, AdmissionError> {
    let Some(actor) = actor else {
        return Ok(AuthorityChange::begin_from_command_line(pool).await?);
    };
    let mut change = AuthorityChange::begin(pool, actor, Permission::AccountsAdmit).await?;
    let settings = read_settings(change.connection()).await?;
    if settings.access == InstanceAccess::Private
        && !repository::is_admitted(change.connection(), actor).await?
    {
        return Err(AdmissionError::ActorNotAdmitted);
    }
    Ok(change)
}

pub(super) async fn grant_admission(
    pool: &PgPool,
    actor: Option<IdentityId>,
    account: &AccountSelector,
) -> Result<AdmissionGrant, AdmissionError> {
    let mut change = begin_change(pool, actor).await?;
    let account = repository::find_account(change.connection(), account)
        .await?
        .ok_or(AdmissionError::UnknownAccount)?;
    if !account.is_verified_user {
        return Err(AdmissionError::AccountNotEligible);
    }

    let source = actor.map_or(AdmissionSource::CommandLine, AdmissionSource::Administrator);
    let newly_admitted =
        repository::insert_admission(change.connection(), account.id, source).await?;
    let admission = repository::find_admission(change.connection(), account.id)
        .await?
        .ok_or(sqlx::Error::RowNotFound)?;
    if newly_admitted {
        record_grant(&mut change, account.id, source).await?;
    }
    change.commit().await?;
    Ok(AdmissionGrant {
        admission,
        newly_admitted,
    })
}

async fn record_grant(
    change: &mut AuthorityChange,
    account: IdentityId,
    source: AdmissionSource,
) -> Result<(), RoleError> {
    change
        .record(
            ADMISSION_GRANTED,
            IDENTITY_TARGET,
            account.as_uuid(),
            json!({ "admission_source": source.key() }),
        )
        .await
}

pub(super) async fn withdraw_admission(
    pool: &PgPool,
    actor: Option<IdentityId>,
    account: &AccountSelector,
) -> Result<(), AdmissionError> {
    let mut change = begin_change(pool, actor).await?;
    let account = repository::find_account(change.connection(), account)
        .await?
        .ok_or(AdmissionError::UnknownAccount)?
        .id;
    if actor == Some(account) {
        return Err(AdmissionError::CannotWithdrawOwnAdmission);
    }
    change.require_manageable_identity(account).await?;
    let administrators = change.count_administrators().await?;

    let source = repository::delete_admission(change.connection(), account)
        .await?
        .ok_or(AdmissionError::NotAdmitted)?;
    change.ensure_administrator_remains(administrators).await?;
    change
        .record(
            ADMISSION_WITHDRAWN,
            IDENTITY_TARGET,
            account.as_uuid(),
            json!({ "admission_source": source }),
        )
        .await?;
    change.commit().await?;
    Ok(())
}

pub(super) async fn find_admission(
    pool: &PgPool,
    actor: IdentityId,
    account: Uuid,
) -> Result<Option<Admission>, AdmissionError> {
    authorize(pool, actor, &[Permission::AccountsAdmit]).await?;
    let account = find_identity(pool, account)
        .await?
        .ok_or(AdmissionError::UnknownAccount)?;
    Ok(repository::find_admission(pool, account).await?)
}

pub(super) async fn list_admissions(
    pool: &PgPool,
    actor: IdentityId,
    filter: &AdmissionFilter,
    page: AdmissionPageRequest,
) -> Result<AdmissionPage, AdmissionError> {
    authorize(pool, actor, &[Permission::AccountsAdmit]).await?;
    let size = usize::from(page.size.get());
    let mut admissions =
        repository::list_admissions(pool, filter, page.before, i64::from(page.size.get()) + 1)
            .await?;
    let has_more = admissions.len() > size;
    admissions.truncate(size);
    let next_cursor = admissions
        .last()
        .filter(|_| has_more)
        .map(|admission| admission.cursor().to_string());
    Ok(AdmissionPage {
        admissions,
        next_cursor,
    })
}

pub(super) async fn list_pending_accounts(
    pool: &PgPool,
    actor: IdentityId,
    username_prefix: Option<&str>,
    page: AdmissionPageRequest,
) -> Result<PendingAccountPage, AdmissionError> {
    authorize(pool, actor, &[Permission::AccountsAdmit]).await?;
    let shows_restrictions = holds_permission(pool, actor, Permission::AccountsRestrict).await?;
    let size = usize::from(page.size.get());
    let mut accounts = repository::list_pending_accounts(
        pool,
        username_prefix,
        page.before,
        i64::from(page.size.get()) + 1,
    )
    .await?;
    let has_more = accounts.len() > size;
    accounts.truncate(size);
    let next_cursor = accounts
        .last()
        .filter(|_| has_more)
        .map(|account| account.cursor().to_string());
    if !shows_restrictions {
        for account in &mut accounts {
            account.restricted = None;
        }
    }
    Ok(PendingAccountPage {
        accounts,
        next_cursor,
    })
}

pub(super) async fn summarize_admissions(
    pool: &PgPool,
    actor: IdentityId,
) -> Result<AdmissionSummary, AdmissionError> {
    authorize(pool, actor, &[Permission::AccountsAdmit]).await?;
    Ok(repository::summarize_admissions(pool).await?)
}

fn select_by_username(username: &str) -> Result<AccountSelector, AdmissionError> {
    Username::parse(username)
        .map(AccountSelector::Username)
        .map_err(|_| AdmissionError::UnknownAccount)
}

pub async fn admit_account_by_username(
    pool: &PgPool,
    username: &str,
) -> Result<bool, AdmissionError> {
    let grant = grant_admission(pool, None, &select_by_username(username)?).await?;
    Ok(grant.newly_admitted)
}

pub async fn withdraw_admission_by_username(
    pool: &PgPool,
    username: &str,
) -> Result<(), AdmissionError> {
    withdraw_admission(pool, None, &select_by_username(username)?).await
}

pub async fn awaits_admission(pool: &PgPool, username: &str) -> Result<bool, sqlx::Error> {
    let Ok(username) = Username::parse(username) else {
        return Ok(false);
    };
    if read_settings(pool).await?.access == InstanceAccess::Public {
        return Ok(false);
    }
    let mut connection = pool.acquire().await?;
    let selector = AccountSelector::Username(username);
    let Some(account) = repository::find_account(&mut connection, &selector).await? else {
        return Ok(false);
    };
    Ok(!repository::is_admitted(&mut *connection, account.id).await?)
}

pub async fn admit_verified_accounts(pool: &PgPool) -> Result<u64, AdmissionError> {
    let mut change = begin_change(pool, None).await?;
    let mut admitted = 0;
    let mut last = None;
    loop {
        let accounts = repository::admit_next_verified_users(
            change.connection(),
            last,
            BULK_ADMISSION_BATCH_SIZE,
        )
        .await?;
        if accounts.is_empty() {
            break;
        }
        last = accounts.last().copied();
        for account in accounts {
            record_grant(&mut change, account, AdmissionSource::CommandLine).await?;
            admitted += 1;
        }
    }
    change.commit().await?;
    Ok(admitted)
}
