// SPDX-License-Identifier: AGPL-3.0-only

mod auth;
mod identities;
mod profiles;
mod users;

pub(crate) use auth::{AuthState, routes};
pub use auth::{
    Password, PasswordError, PasswordHasher, PasswordHashingError, RegisterUserError, Registration,
    RegistrationError, register_user,
};
pub use identities::{IdentityId, IdentityKind, Username, UsernameError};
pub use profiles::{DisplayName, DisplayNameError, PublicProfile, find_public_profile_by_username};
pub use users::{
    ConfirmEmailVerificationError, EmailAddress, EmailAddressError, EmailVerificationLimits,
    EmailVerificationToken, IssueEmailVerificationError, IssuedEmailVerification, RecipientHashKey,
    RecipientHashKeyError, RegistrationCleanup, SendVerificationEmailError,
    VerificationEmailSettings, clean_up_registrations, confirm_email_verification,
    find_pending_registration, issue_email_verification, run_registration_cleanup,
    send_verification_email,
};
