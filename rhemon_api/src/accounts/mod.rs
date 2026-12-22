// SPDX-License-Identifier: AGPL-3.0-only

mod auth;
mod badges;
mod bots;
mod email_layout;
mod email_outbox;
mod identities;
mod profiles;
mod restrictions;
mod secret_token;
mod sessions;
mod users;

use axum::Router;

pub(crate) use auth::{AllowedOrigin, AuthState, password_reset_backlog, record_client_request};
pub use auth::{
    OperatorPasswordReset, OperatorPasswordResetError, Password, PasswordError, PasswordHasher,
    PasswordHashingError, PasswordResetCleanup, PasswordResetEmailDeliveries,
    PasswordResetEmailSettings, RegisterUserError, Registration, RegistrationError,
    clean_up_password_resets, deliver_password_reset_emails, issue_password_reset_by_operator,
    register_user, request_password_reset, run_password_reset_cleanup,
};
pub(crate) use badges::list_exported_badges;
pub use badges::{
    AwardBadgeError, Badge, BadgeAward, BadgeCategory, BadgeOrigin, BadgeRevocation, HeldBadge,
    RevokeBadgeError, award_badge, list_held_badges, revoke_badge,
};
pub use bots::{
    BotCapability, BotLimits, BotPrincipal, BotPublicationError, BotPublishingBudget, BotSettings,
    BotState, PublicBot,
};
pub(crate) use bots::{
    BotWrite, Contributor, authenticate_bots, confirm_bot_publication,
    list_exported_bot_capability_grants, list_exported_bot_capability_requests,
    list_exported_bot_tokens, list_exported_bots, list_owner_bot_ids,
};
pub use identities::{IdentityId, IdentityKind, Username, UsernameError};
pub(crate) use identities::{
    find_active_identity, find_active_identity_by_username, find_identity, find_verified_user,
    find_verified_user_by_username,
};
pub use profiles::{
    Biography, BiographyError, ChangeProfileDocumentError, DisplayName, DisplayNameError,
    FindProfileDocumentError, ProfileDocument, ProfileDocumentVisibility, ProfileRevisionId,
    PublicProfile, PublishProfileDocumentError, StoredProfileDocumentError,
    delete_profile_document, find_public_profile_by_username, read_own_profile_document,
    read_public_profile_document, set_profile_document_visibility,
};
pub(crate) use profiles::{
    find_current_profile_document_bytes, find_current_profile_document_value,
    find_exported_profile, find_exported_profile_document, find_own_profile_document,
    find_profile_document_language, is_blank_character, is_spoofing_character,
    publish_profile_document_in_transaction, respond_with_own_document,
};
pub use restrictions::{AccountRestricted, ContributionError};
pub(crate) use restrictions::{
    ContributorSession, is_restricted, list_exported_restrictions, require_unrestricted,
    restriction_is_active,
};
pub(crate) use sessions::{
    CsrfProtectedSession, CurrentSession, SessionSettings, list_exported_sessions, private_json,
};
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
pub(crate) use users::{
    ExportedAccount, email_verification_backlog, find_exported_account, registration_is_expired,
};
pub use users::{OperatorVerification, VerifyAccountError, verify_account_by_operator};

pub(crate) fn routes() -> Router<crate::state::AppState> {
    auth::routes()
        .merge(sessions::routes())
        .merge(profiles::routes())
        .merge(badges::routes())
        .merge(restrictions::routes())
        .merge(bots::routes())
}
