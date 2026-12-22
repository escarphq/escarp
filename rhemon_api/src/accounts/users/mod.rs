// SPDX-License-Identifier: AGPL-3.0-only

mod cleanup;
mod email;
mod export;
mod models;
mod repository;
mod service;
mod verification;
mod verification_delivery;
mod verification_mail;

pub use cleanup::{RegistrationCleanup, clean_up_registrations, run_registration_cleanup};
pub use email::{EmailAddress, EmailAddressError};
pub(crate) use export::{ExportedAccount, find_exported_account};
pub(crate) use models::Account;
pub(super) use repository::lock_recipient;
pub(crate) use repository::registration_is_expired;
pub(crate) use repository::{email_verification_backlog, find_account};
pub(super) use service::{CreateUserError, NewUser, create_user, reclaim_expired_registrations};
pub use verification::{
    ConfirmEmailVerificationError, EmailVerificationLimits, EmailVerificationToken,
    IssueEmailVerificationError, IssuedEmailVerification, OperatorVerification, RecipientHashKey,
    RecipientHashKeyError, VerifyAccountError, confirm_email_verification,
    issue_email_verification, verify_account_by_operator,
};
pub use verification_delivery::{
    VerificationEmailDeliveries, deliver_verification_emails, request_verification_email,
    run_verification_email_delivery,
};
pub use verification_mail::{
    SendVerificationEmailError, VerificationEmailSettings, send_verification_email,
};
