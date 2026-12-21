// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    code::InvitationCode,
    models::{
        CreatedInvitation, Invitation, InvitationExpiry, InvitationFilter, InvitationPage,
        InvitationStatus, NewInvitation,
    },
    repository,
};
use crate::{
    accounts::IdentityId,
    moderation::{PageRequest, is_future_timestamp},
    permissions::{AuthorityChange, Permission, RoleError, authorize},
};

const INVITATION_TARGET: &str = "invitation";
const IDENTITY_TARGET: &str = "identity";
const ADMISSION_WITHDRAWN: &str = "admission.withdrawn";

#[derive(Debug, thiserror::Error)]
pub enum InvitationError {
    #[error("the invitation does not exist")]
    NotFound,
    #[error("the invitation has already been redeemed")]
    Redeemed,
    #[error("the invitation has already been revoked")]
    Revoked,
    #[error("the invitation must expire in the future")]
    ExpiryNotInFuture,
    #[error("failed to generate an invitation code")]
    Random(#[source] getrandom::Error),
    #[error(transparent)]
    Authority(#[from] RoleError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub async fn create_invitation(
    pool: &PgPool,
    public_app_url: &str,
    actor: Option<IdentityId>,
    invitation: NewInvitation,
) -> Result<CreatedInvitation, InvitationError> {
    let mut change = begin_change(pool, actor).await?;
    if let InvitationExpiry::At(timestamp) = &invitation.expiry
        && !is_future_timestamp(change.connection(), timestamp).await?
    {
        return Err(InvitationError::ExpiryNotInFuture);
    }
    let id = Uuid::now_v7();
    let code = InvitationCode::generate().map_err(InvitationError::Random)?;
    repository::insert_invitation(change.connection(), id, &code, &invitation, actor).await?;
    let invitation = read_invitation(&mut change, id).await?;
    change
        .record(
            "invitation.created",
            INVITATION_TARGET,
            id,
            json!({ "kind": invitation.kind, "expires_at": invitation.expires_at }),
        )
        .await?;
    change.commit().await?;

    let code = code.reveal();
    Ok(CreatedInvitation {
        invitation,
        link: format!("{public_app_url}/invite#code={code}"),
        code,
    })
}

pub async fn revoke_invitation(
    pool: &PgPool,
    actor: Option<IdentityId>,
    id: Uuid,
) -> Result<Invitation, InvitationError> {
    let mut change = begin_change(pool, actor).await?;
    let registration = repository::lock_unverified_redeemer(change.connection(), id).await?;
    let withdrawn_admission = match registration {
        Some(account) => {
            repository::delete_invitation_admission(change.connection(), id, account).await?
        }
        None => false,
    };
    let status = repository::lock_invitation(change.connection(), id)
        .await?
        .ok_or(InvitationError::NotFound)?;
    match status {
        InvitationStatus::Revoked => return Err(InvitationError::Revoked),
        InvitationStatus::Redeemed => return Err(InvitationError::Redeemed),
        InvitationStatus::PendingVerification if registration.is_none() => {
            return Err(InvitationError::Redeemed);
        }
        _ => {}
    }
    repository::mark_invitation_revoked(change.connection(), id, actor).await?;
    let invitation = read_invitation(&mut change, id).await?;
    change
        .record("invitation.revoked", INVITATION_TARGET, id, json!({}))
        .await?;
    if let (Some(account), true) = (registration, withdrawn_admission) {
        change
            .record(
                ADMISSION_WITHDRAWN,
                IDENTITY_TARGET,
                account.as_uuid(),
                json!({ "admission_source": "invitation" }),
            )
            .await?;
    }
    change.commit().await?;
    Ok(invitation)
}

pub(super) async fn show_invitation(
    pool: &PgPool,
    actor: IdentityId,
    id: Uuid,
) -> Result<Invitation, InvitationError> {
    authorize(pool, actor, &[Permission::InvitationsManage]).await?;
    repository::find_invitation(pool, id)
        .await?
        .ok_or(InvitationError::NotFound)
}

pub async fn list_invitations(
    pool: &PgPool,
    actor: Option<IdentityId>,
    filter: InvitationFilter,
    page: PageRequest,
) -> Result<InvitationPage, InvitationError> {
    if let Some(actor) = actor {
        authorize(pool, actor, &[Permission::InvitationsManage]).await?;
    }
    let mut invitations =
        repository::list_invitations(pool, filter, page.before, page.fetch_limit()).await?;
    let next_cursor = page.truncate(&mut invitations, |invitation| invitation.id);
    Ok(InvitationPage {
        invitations,
        next_cursor,
    })
}

async fn begin_change(
    pool: &PgPool,
    actor: Option<IdentityId>,
) -> Result<AuthorityChange, RoleError> {
    match actor {
        Some(actor) => AuthorityChange::begin(pool, actor, Permission::InvitationsManage).await,
        None => AuthorityChange::begin_from_command_line(pool).await,
    }
}

async fn read_invitation(
    change: &mut AuthorityChange,
    id: Uuid,
) -> Result<Invitation, InvitationError> {
    repository::find_invitation(change.connection(), id)
        .await?
        .ok_or(InvitationError::NotFound)
}
