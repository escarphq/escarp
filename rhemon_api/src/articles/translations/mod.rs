// SPDX-License-Identifier: AGPL-3.0-only

mod handlers;
mod limits;
mod repository;
mod service;

pub(crate) use handlers::reject_undetermined_article;
pub(super) use handlers::{TranslatedArticleResponse, reject_taken_language, routes};
pub use limits::{TRANSLATION_LINK_CHANGES_PER_ACCOUNT, TranslationLinkLimitExceeded};
pub use service::{
    ArticleTranslations, LinkTranslationError, TranslatedArticle, TranslationAction,
    UnlinkTranslationError, link_article_translation, list_article_translations,
    unlink_article_translation,
};
pub(super) use service::{
    find_article_with_taken_language, join_source_group, lock_translation_source,
};
