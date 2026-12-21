// SPDX-License-Identifier: AGPL-3.0-only

mod admissions;
mod export;
mod gate;
mod invitations;
mod public_routes;
mod settings;
mod visibility;

use axum::Router;

use crate::state::AppState;

pub use admissions::{
    AdmissionError, admit_account_by_username, admit_verified_accounts, awaits_admission,
    withdraw_admission_by_username,
};
pub(crate) use admissions::{AdmissionSource, insert_admission, is_admitted};
pub(crate) use export::{find_exported_admission, find_exported_invitation};
pub(crate) use gate::guard_private_instance;
pub use invitations::{
    CreatedInvitation, Invitation, InvitationError, InvitationExpiry, InvitationFilter,
    InvitationInputError, InvitationKind, InvitationPage, InvitationRejection, InvitationStatus,
    NewInvitation, RegistrationRejection, create_invitation, list_invitations, revoke_invitation,
};
pub(crate) use invitations::{
    InvitationChecks, InvitationState, PresentedInvitation, RedemptionError,
    erase_invitation_personal_data, find_invitation_holder, lock_and_release_invitations,
    redeem_invitation, require_registration_access,
};
pub use settings::{
    InstanceAccess, RegistrationMode, SettingsChange, SettingsError, SettingsRecord,
    change_settings, read_settings_record,
};
pub(crate) use settings::{read_settings, share_settings};
pub(crate) use visibility::may_read_content;

pub use crate::moderation::{ActorReference, PageRequest};

pub(crate) fn routes() -> Router<AppState> {
    settings::routes()
        .merge(admissions::routes())
        .merge(invitations::routes())
}
