// SPDX-License-Identifier: AGPL-3.0-only

mod handlers;
mod models;
mod repository;
mod service;

pub(super) use handlers::routes;
pub(crate) use models::AdmissionSource;
pub(crate) use repository::{insert_admission, is_admitted};
pub use service::{
    AdmissionError, admit_account_by_username, admit_verified_accounts, awaits_admission,
    withdraw_admission_by_username,
};
