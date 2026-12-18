// SPDX-License-Identifier: AGPL-3.0-only

mod email;
mod models;
mod repository;
mod service;

pub use email::{EmailAddress, EmailAddressError};
pub use service::{CreateUserError, NewUser, create_user};
