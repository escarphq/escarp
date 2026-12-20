// SPDX-License-Identifier: AGPL-3.0-only

mod handlers;
mod repository;
mod service;

pub(super) use handlers::routes;
pub use service::{
    ArticleLanguageChange, ArticleLanguageChangeId, ArticleLanguageChangePage,
    ChangeArticleLanguageError, change_article_language, list_article_language_changes,
};
