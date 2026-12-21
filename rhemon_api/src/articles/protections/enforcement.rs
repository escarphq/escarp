// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

use super::repository;
use crate::{
    accounts::IdentityId,
    articles::ArticleId,
    error::{ApiError, ErrorDetails},
    permissions::{Permission, holds_permission},
};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the article is protected from changes")]
pub struct ArticleProtected {
    pub expires_at: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum EditArticleError {
    #[error(transparent)]
    Protected(#[from] ArticleProtected),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<ArticleProtected> for ApiError {
    fn from(protected: ArticleProtected) -> Self {
        let message = protected.to_string();
        let mut details = ErrorDetails::new();
        details.insert("expires_at".to_owned(), json!(protected.expires_at));
        Self::forbidden_with_details("article_protected", message, details)
    }
}

pub(in crate::articles) async fn require_editable(
    connection: &mut PgConnection,
    article: ArticleId,
    actor: IdentityId,
) -> Result<(), EditArticleError> {
    let Some(protection) = repository::find_active_protection(&mut *connection, article).await?
    else {
        return Ok(());
    };
    if holds_permission(connection, actor, Permission::ArticlesEditProtected).await? {
        return Ok(());
    }
    Err(ArticleProtected {
        expires_at: protection.expires_at,
    }
    .into())
}

pub(in crate::articles) async fn require_translations_editable(
    connection: &mut PgConnection,
    translation_group: Uuid,
    actor: IdentityId,
) -> Result<(), EditArticleError> {
    match repository::find_protected_translation(&mut *connection, translation_group).await? {
        Some(article) => require_editable(connection, article, actor).await,
        None => Ok(()),
    }
}
