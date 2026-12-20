// SPDX-License-Identifier: AGPL-3.0-only

mod handlers;
mod limits;
mod repository;
mod service;
mod validation;

pub(super) use handlers::routes;
pub use limits::{ADDRESS_CHANGES_PER_ACCOUNT, ADDRESS_CLAIMS_PER_ARTICLE, AddressLimitExceeded};
pub(super) use repository::claim_address;
pub use service::{
    ArticleAddressChange, ArticleAddressChangeId, ArticleAddressChangePage, ArticleSlugChange,
    ChangeArticleAddressError, change_article_language, change_article_slug,
    list_article_address_changes,
};
pub use validation::{AddressChangeReason, AddressChangeReasonError};
