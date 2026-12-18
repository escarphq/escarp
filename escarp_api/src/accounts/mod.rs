// SPDX-License-Identifier: AGPL-3.0-only

mod auth;
mod badges;
mod identities;
mod profiles;
mod sessions;
mod users;

use axum::Router;

pub(crate) use auth::AuthState;
pub use auth::{
    Password, PasswordError, PasswordHasher, PasswordHashingError, RegisterUserError, Registration,
    RegistrationError, register_user,
};
pub use badges::{
    AwardBadgeError, Badge, BadgeAward, BadgeCategory, BadgeOrigin, BadgeRevocation, HeldBadge,
    RevokeBadgeError, award_badge, list_held_badges, revoke_badge,
};
pub use identities::{IdentityId, IdentityKind, Username, UsernameError};
pub(crate) use identities::{find_active_identity, find_identity, find_verified_user_by_username};
pub(crate) use profiles::is_spoofing_character;
pub use profiles::{
    Biography, BiographyError, DisplayName, DisplayNameError, PublicProfile,
    find_public_profile_by_username,
};
pub(crate) use sessions::{CsrfProtectedSession, CurrentSession, SessionSettings, private_json};
pub use sessions::{clean_up_expired_sessions, run_session_cleanup};
pub use users::{
    ConfirmEmailVerificationError, EmailAddress, EmailAddressError, EmailVerificationLimits,
    EmailVerificationToken, IssueEmailVerificationError, IssuedEmailVerification, RecipientHashKey,
    RecipientHashKeyError, RegistrationCleanup, SendVerificationEmailError,
    VerificationEmailDeliveries, VerificationEmailSettings, clean_up_registrations,
    confirm_email_verification, deliver_verification_emails, issue_email_verification,
    request_verification_email, run_registration_cleanup, run_verification_email_delivery,
    send_verification_email,
};

pub(crate) fn routes() -> Router<crate::state::AppState> {
    auth::routes()
        .merge(sessions::routes())
        .merge(profiles::routes())
        .merge(badges::routes())
}
