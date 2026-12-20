// SPDX-License-Identifier: AGPL-3.0-only

mod handlers;
mod repository;
mod service;

pub(super) use handlers::routes;
pub use service::{
    LanguageAddressChange, LanguageAddressChangeId, LanguageAddressChangePage,
    LanguageAddressEvent, SlugTransition, list_language_address_changes,
};
