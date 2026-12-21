// SPDX-License-Identifier: AGPL-3.0-only

mod catalog;
mod handlers;
mod limits;
mod repository;
mod service;

pub(crate) use catalog::parse_requested_text_kind;
pub use catalog::{TextKind, TextKindError};
pub(super) use handlers::routes;
pub use limits::{
    TEXT_KIND_CHANGES_PER_ACCOUNT, TEXT_KIND_CHANGES_PER_ARTICLE, TextKindLimitExceeded,
};
pub use service::{ChangeTextKindError, change_article_text_kind};
