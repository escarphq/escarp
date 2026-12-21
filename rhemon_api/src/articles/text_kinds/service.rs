// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::PgPool;
use uuid::Uuid;

use super::{
    TextKind, TextKindLimitExceeded,
    limits::{check_account_changes, check_article_changes},
    repository::{self, NewTextKindChange},
};
use crate::{
    accounts::{AccountRestricted, ContributionError, IdentityId},
    articles::{
        ArticleId, ArticleLookup, ArticleProtected, EditArticleError, limits::lock_contributor,
        protections::require_editable,
    },
};

#[derive(Debug, thiserror::Error)]
pub enum ChangeTextKindError {
    #[error("the article does not exist")]
    NotFound,
    #[error("the text kind of the article has changed")]
    Conflict { current: TextKind },
    #[error("the account has changed too many text kinds, try again later")]
    AccountLimitExceeded(TextKindLimitExceeded),
    #[error("the text kind of the article has changed too often, try again later")]
    ArticleLimitExceeded(TextKindLimitExceeded),
    #[error(transparent)]
    AccountRestricted(#[from] AccountRestricted),
    #[error(transparent)]
    ArticleProtected(#[from] ArticleProtected),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<EditArticleError> for ChangeTextKindError {
    fn from(error: EditArticleError) -> Self {
        match error {
            EditArticleError::Protected(protected) => protected.into(),
            EditArticleError::Database(error) => Self::Database(error),
        }
    }
}

impl From<ContributionError> for ChangeTextKindError {
    fn from(error: ContributionError) -> Self {
        match error {
            ContributionError::Restricted(restricted) => restricted.into(),
            ContributionError::Database(error) => Self::Database(error),
        }
    }
}

pub async fn change_article_text_kind(
    db: &PgPool,
    article: &ArticleLookup,
    expected: TextKind,
    text_kind: TextKind,
    actor: IdentityId,
) -> Result<ArticleId, ChangeTextKindError> {
    let mut transaction = db.begin().await?;
    lock_contributor(&mut transaction, actor).await?;
    let article = repository::lock_article(&mut transaction, article)
        .await?
        .ok_or(ChangeTextKindError::NotFound)?;
    let current = TextKind::from_stored(&article.text_kind);
    if current == text_kind {
        return Ok(article.id);
    }
    require_editable(&mut transaction, article.id, actor).await?;
    if current != expected {
        return Err(ChangeTextKindError::Conflict { current });
    }
    check_account_changes(&mut transaction, actor)
        .await?
        .map_err(ChangeTextKindError::AccountLimitExceeded)?;
    check_article_changes(&mut transaction, article.id)
        .await?
        .map_err(ChangeTextKindError::ArticleLimitExceeded)?;

    repository::update_text_kind(&mut transaction, article.id, text_kind).await?;
    repository::insert_text_kind_change(
        &mut transaction,
        &NewTextKindChange {
            id: Uuid::now_v7(),
            article: article.id,
            previous_text_kind: current,
            text_kind,
            actor,
            after_revision: article.head_revision_id,
        },
    )
    .await?;
    transaction.commit().await?;
    Ok(article.id)
}
