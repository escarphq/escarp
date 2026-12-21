// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    models::{OwnRestriction, Restriction, RestrictionPage},
    repository,
};
use crate::{
    accounts::{IdentityId, find_active_identity, find_identity},
    moderation::{ModerationNotice, PageRequest, StateFilter},
    permissions::{AuthorityChange, Permission, RoleError, authorize},
};

const IDENTITY_TARGET: &str = "identity";

#[derive(Debug, thiserror::Error)]
pub(super) enum RestrictionError {
    #[error("the account, bot or restriction does not exist")]
    NotFound,
    #[error("an account cannot restrict itself")]
    CannotRestrictSelf,
    #[error("the account or bot is already restricted")]
    AlreadyRestricted,
    #[error("the restriction has already ended")]
    Ended,
    #[error("the restriction must expire in the future")]
    ExpiryNotInFuture,
    #[error(transparent)]
    Authority(#[from] RoleError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub(super) async fn restrict_identity(
    pool: &PgPool,
    actor: IdentityId,
    identity: Uuid,
    notice: &ModerationNotice,
) -> Result<Restriction, RestrictionError> {
    let mut change = AuthorityChange::begin(pool, actor, Permission::AccountsRestrict).await?;
    let identity = find_active_identity(change.connection(), identity)
        .await?
        .ok_or(RestrictionError::NotFound)?;
    if identity == actor {
        return Err(RestrictionError::CannotRestrictSelf);
    }
    change.require_manageable_identity(identity).await?;
    let administrators = change.count_administrators().await?;
    repository::lock_contributions(change.connection(), identity).await?;
    if !notice.expires_in_future(change.connection()).await? {
        return Err(RestrictionError::ExpiryNotInFuture);
    }
    repository::close_expired_restriction(change.connection(), identity).await?;
    let id = Uuid::now_v7();
    if !repository::insert_restriction(change.connection(), id, identity, notice, actor).await? {
        return Err(RestrictionError::AlreadyRestricted);
    }
    change.ensure_administrator_remains(administrators).await?;
    let restriction = repository::read_restriction(change.connection(), id).await?;
    change
        .record(
            "account.restricted",
            IDENTITY_TARGET,
            identity.as_uuid(),
            json!({ "restriction_id": id, "expires_at": restriction.expires_at }),
        )
        .await?;
    change.commit().await?;
    Ok(restriction)
}

pub(super) async fn lift_restriction(
    pool: &PgPool,
    actor: IdentityId,
    id: Uuid,
    note: Option<&str>,
) -> Result<Restriction, RestrictionError> {
    let mut change = AuthorityChange::begin(pool, actor, Permission::AccountsRestrict).await?;
    let identity = repository::find_restricted_identity(change.connection(), id)
        .await?
        .ok_or(RestrictionError::NotFound)?;
    change.require_manageable_identity(identity).await?;
    if !repository::end_restriction(change.connection(), id, actor, note).await? {
        return Err(RestrictionError::Ended);
    }
    let restriction = repository::read_restriction(change.connection(), id).await?;
    change
        .record(
            "account.restriction_lifted",
            IDENTITY_TARGET,
            identity.as_uuid(),
            json!({ "restriction_id": id, "expires_at": restriction.expires_at }),
        )
        .await?;
    change.commit().await?;
    Ok(restriction)
}

pub(super) async fn find_own_restriction(
    pool: &PgPool,
    identity: IdentityId,
) -> Result<Option<OwnRestriction>, sqlx::Error> {
    repository::find_active_restriction(pool, identity).await
}

pub(super) async fn list_identity_restrictions(
    pool: &PgPool,
    actor: IdentityId,
    identity: Uuid,
    page: PageRequest,
) -> Result<RestrictionPage, RestrictionError> {
    authorize(pool, actor, &[Permission::AccountsRestrict]).await?;
    let identity = find_identity(pool, identity)
        .await?
        .ok_or(RestrictionError::NotFound)?;
    let restrictions =
        repository::list_identity_restrictions(pool, identity, page.before, page.fetch_limit())
            .await?;
    Ok(restriction_page(page, restrictions))
}

pub(super) async fn list_restrictions(
    pool: &PgPool,
    actor: IdentityId,
    state: StateFilter,
    page: PageRequest,
) -> Result<RestrictionPage, RestrictionError> {
    authorize(pool, actor, &[Permission::AccountsRestrict]).await?;
    let restrictions =
        repository::list_restrictions(pool, state.active_only(), page.before, page.fetch_limit())
            .await?;
    Ok(restriction_page(page, restrictions))
}

fn restriction_page(page: PageRequest, mut restrictions: Vec<Restriction>) -> RestrictionPage {
    let next_cursor = page.truncate(&mut restrictions, |restriction| restriction.id);
    RestrictionPage {
        restrictions,
        next_cursor,
    }
}
