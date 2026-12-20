// SPDX-License-Identifier: AGPL-3.0-only

mod handlers;
mod repository;
mod service;

pub(super) use handlers::routes;
pub(super) use service::record_language_change;
pub use service::{
    ArticleLanguageChange, ArticleLanguageChangeId, ArticleLanguageChangePage,
    list_article_language_changes,
};
