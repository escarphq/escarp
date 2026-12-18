// SPDX-License-Identifier: AGPL-3.0-only

mod email;
mod models;
pub mod repository;
mod service;

pub use email::{EmailAddress, EmailAddressError};
pub use models::UserEmailId;
pub use service::{CreateUserError, NewUser, create_user};
