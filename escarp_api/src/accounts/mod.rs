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
    VerificationEmailDeliveries, VerificationEmailSettings, clean_up_registrations,
    confirm_email_verification, deliver_verification_emails, issue_email_verification,
    request_verification_email, run_registration_cleanup, run_verification_email_delivery,
    send_verification_email,
};
