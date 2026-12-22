// SPDX-License-Identifier: AGPL-3.0-only

mod email_request_queue;
mod handlers;
mod login;
mod origin;
mod password;
mod password_change;
mod password_reset;
mod registration;
mod repository;

pub(crate) use handlers::{AuthState, record_client_request, routes};
pub(crate) use origin::AllowedOrigin;
pub use password::{Password, PasswordError, PasswordHasher, PasswordHashingError};
pub(crate) use password_reset::password_reset_backlog;
pub use password_reset::{
    OperatorPasswordReset, OperatorPasswordResetError, PasswordResetCleanup,
    PasswordResetEmailDeliveries, PasswordResetEmailSettings, clean_up_password_resets,
    deliver_password_reset_emails, issue_password_reset_by_operator, request_password_reset,
    run_password_reset_cleanup,
};
pub use registration::{RegisterUserError, Registration, RegistrationError, register_user};
