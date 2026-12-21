// SPDX-License-Identifier: AGPL-3.0-only

mod administrator;
mod audit_log;
mod catalog;
mod export;
mod handlers;
mod identity_search;
mod models;
mod repository;
mod service;

pub use administrator::{AdministratorGrant, GrantAdministratorError, grant_administrator};
pub use catalog::{Permission, PermissionSet};
pub(crate) use export::list_exported_roles;
pub(crate) use handlers::routes;
pub use models::{RoleId, RoleName};
pub(crate) use service::{
    AuthorityChange, RoleError, authorize, authorize_in_transaction, holds_permission,
};
