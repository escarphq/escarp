// SPDX-License-Identifier: AGPL-3.0-only

mod enforcement;
mod handlers;
mod models;
mod repository;
mod service;

pub use enforcement::{ArticleProtected, EditArticleError};
pub(super) use enforcement::{require_editable, require_translations_editable};
pub(super) use handlers::routes;
