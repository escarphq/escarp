// SPDX-License-Identifier: AGPL-3.0-only

mod email;
mod models;
mod repository;
mod service;
mod verification;

pub use email::{EmailAddress, EmailAddressError};
pub(super) use repository::reclaim_expired_registration;
pub(super) use service::{CreateUserError, NewUser, create_user};
pub use verification::{
    ConfirmEmailVerificationError, EmailVerificationToken, IssueEmailVerificationError,
    confirm_email_verification, issue_email_verification,
};
