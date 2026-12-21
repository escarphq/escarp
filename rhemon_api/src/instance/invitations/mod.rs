// SPDX-License-Identifier: AGPL-3.0-only

mod check;
mod code;
mod handlers;
mod models;
mod redemption;
mod release;
mod repository;
mod service;
mod state;
mod status;

use axum::Router;

use crate::state::AppState;

pub(crate) use check::InvitationChecks;
pub(crate) use code::InvitationCode;
pub use models::{
    CreatedInvitation, Invitation, InvitationExpiry, InvitationFilter, InvitationInputError,
    InvitationKind, InvitationPage, InvitationStatus, NewInvitation,
};
pub use redemption::{InvitationRejection, RegistrationRejection};
pub(crate) use redemption::{
    PresentedInvitation, RedemptionError, UsableInvitation, find_usable_invitation,
    redeem_invitation, require_registration_access,
};
pub(crate) use release::{
    erase_invitation_personal_data, find_invitation_holder, lock_and_release_invitations,
};
pub use service::{InvitationError, create_invitation, list_invitations, revoke_invitation};
pub(crate) use state::InvitationState;

pub(super) fn routes() -> Router<AppState> {
    check::routes().merge(handlers::routes())
}
