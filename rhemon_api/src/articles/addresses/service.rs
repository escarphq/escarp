// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    AddressChangeReason, AddressLimitExceeded,
    limits::{check_account_changes, check_article_claims},
    repository::{self, AddressChangeRow, NewAddressChange},
};
use crate::{
    accounts::{AccountRestricted, ContributionError, IdentityId, IdentityKind},
    articles::{
        ArticleId, ArticleLookup, ArticleProtected, ArticleSlug, EditArticleError,
        FindArticleError, PageSize,
        languages::record_language_change,
        limits::lock_contributor,
        protections::require_editable,
        repository::find_article_head,
        service::{fetch_limit, truncate_to_page},
        translations::find_article_with_taken_language,
    },
    content_language::ContentLanguage,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct ArticleAddressChangeId(Uuid);

impl ArticleAddressChangeId {
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }

    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl From<Uuid> for ArticleAddressChangeId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleAddressChange {
    pub id: ArticleAddressChangeId,
    pub previous_language: ContentLanguage,
    pub previous_address_id: Uuid,
    pub previous_slug: Option<String>,
    pub language: ContentLanguage,
    pub address_id: Uuid,
    pub slug: Option<String>,
    pub reason: Option<String>,
    pub reason_redacted: bool,
    pub actor_id: Option<IdentityId>,
    pub actor_username: Option<String>,
    pub actor_kind: Option<IdentityKind>,
    pub created_at: String,
}

impl TryFrom<AddressChangeRow> for ArticleAddressChange {
    type Error = sqlx::Error;

    fn try_from(row: AddressChangeRow) -> Result<Self, Self::Error> {
        let actor_kind = row
            .actor_kind
            .map(IdentityKind::try_from)
            .transpose()
            .map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
        Ok(Self {
            id: row.id,
            previous_language: ContentLanguage::from_stored(&row.previous_language),
            previous_address_id: row.previous_address_id,
            previous_slug: row.previous_slug,
            language: ContentLanguage::from_stored(&row.language),
            address_id: row.address_id,
            slug: row.slug,
            reason: row.reason,
            reason_redacted: row.reason_redacted,
            actor_id: row.actor_id,
            actor_username: row.actor_username,
            actor_kind,
            created_at: row.created_at,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleAddressChangePage {
    pub article_id: ArticleId,
    pub language: ContentLanguage,
    pub slug: String,
    pub changes: Vec<ArticleAddressChange>,
    pub next_cursor: Option<ArticleAddressChangeId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleSlugChange {
    pub expected: ArticleSlug,
    pub slug: ArticleSlug,
    pub reason: AddressChangeReason,
}

struct RequestedAddress<'a> {
    expected_language: ContentLanguage,
    language: Option<ContentLanguage>,
    slug: Option<&'a ArticleSlugChange>,
}

#[derive(Debug, thiserror::Error)]
pub enum ChangeArticleAddressError {
    #[error("the article does not exist")]
    NotFound,
    #[error("the language of an article cannot be changed to und")]
    Undetermined,
    #[error("the article needs a language before its slug can change")]
    LanguageRequired,
    #[error("the language of the article has changed")]
    LanguageConflict { current: ContentLanguage },
    #[error("the slug of the article has changed")]
    SlugConflict { current: String },
    #[error("slug is already taken")]
    SlugTaken,
    #[error("an article in this language is already linked")]
    TranslationExists { article: ArticleId },
    #[error("the account has changed too many addresses")]
    AccountLimitExceeded(AddressLimitExceeded),
    #[error("the article has received too many new addresses, try again later")]
    ArticleLimitExceeded(AddressLimitExceeded),
    #[error(transparent)]
    AccountRestricted(#[from] AccountRestricted),
    #[error(transparent)]
    ArticleProtected(#[from] ArticleProtected),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<EditArticleError> for ChangeArticleAddressError {
    fn from(error: EditArticleError) -> Self {
        match error {
            EditArticleError::Protected(protected) => protected.into(),
            EditArticleError::Database(error) => Self::Database(error),
        }
    }
}

impl From<ContributionError> for ChangeArticleAddressError {
    fn from(error: ContributionError) -> Self {
        match error {
            ContributionError::Restricted(restricted) => restricted.into(),
            ContributionError::Database(error) => Self::Database(error),
        }
    }
}

pub async fn change_article_language(
    db: &PgPool,
    article: &ArticleLookup,
    expected: ContentLanguage,
    language: ContentLanguage,
    slug: Option<&ArticleSlugChange>,
    actor: IdentityId,
) -> Result<(), ChangeArticleAddressError> {
    if language == ContentLanguage::UNDETERMINED {
        return Err(ChangeArticleAddressError::Undetermined);
    }
    change_article_address(
        db,
        article,
        &RequestedAddress {
            expected_language: expected,
            language: Some(language),
            slug,
        },
        actor,
    )
    .await
}

pub async fn change_article_slug(
    db: &PgPool,
    article: &ArticleLookup,
    expected_language: ContentLanguage,
    slug: &ArticleSlugChange,
    actor: IdentityId,
) -> Result<(), ChangeArticleAddressError> {
    change_article_address(
        db,
        article,
        &RequestedAddress {
            expected_language,
            language: None,
            slug: Some(slug),
        },
        actor,
    )
    .await
}

async fn change_article_address(
    db: &PgPool,
    article: &ArticleLookup,
    requested: &RequestedAddress<'_>,
    actor: IdentityId,
) -> Result<(), ChangeArticleAddressError> {
    let mut transaction = db.begin().await?;
    lock_contributor(&mut transaction, actor).await?;
    let article = repository::lock_article_address(&mut transaction, article)
        .await?
        .ok_or(ChangeArticleAddressError::NotFound)?;
    let current_language = ContentLanguage::from_stored(&article.language);
    let language = requested.language.unwrap_or(current_language);
    let slug = requested
        .slug
        .map_or(article.slug.as_str(), |change| change.slug.as_str());
    let changes_language = language != current_language;
    let changes_slug = slug != article.slug;

    if !changes_language && !changes_slug {
        return Ok(());
    }
    require_editable(&mut transaction, article.id, actor).await?;
    if current_language != requested.expected_language {
        return Err(ChangeArticleAddressError::LanguageConflict {
            current: current_language,
        });
    }
    if let Some(change) = requested.slug
        && change.expected.as_str() != article.slug
    {
        return Err(ChangeArticleAddressError::SlugConflict {
            current: article.slug,
        });
    }
    if language == ContentLanguage::UNDETERMINED {
        return Err(ChangeArticleAddressError::LanguageRequired);
    }
    check_account_changes(&mut transaction, actor)
        .await?
        .map_err(ChangeArticleAddressError::AccountLimitExceeded)?;

    let owner = repository::find_address_owner(&mut transaction, language, slug).await?;
    if owner
        .as_ref()
        .is_some_and(|owner| owner.redacted || owner.article_id != article.id)
    {
        return Err(ChangeArticleAddressError::SlugTaken);
    }
    let claims_address = owner.is_none();
    if claims_address {
        check_article_claims(&mut transaction, article.id)
            .await?
            .map_err(ChangeArticleAddressError::ArticleLimitExceeded)?;
        if !repository::claim_address(&mut transaction, article.id, language, slug).await? {
            return Err(ChangeArticleAddressError::SlugTaken);
        }
    }

    if changes_language
        && let Some(group) = article.translation_group_id
        && let Some(existing) =
            find_article_with_taken_language(&mut transaction, group, language).await?
    {
        return Err(ChangeArticleAddressError::TranslationExists { article: existing });
    }
    repository::update_article_address(&mut transaction, article.id, language, slug).await?;
    if changes_language {
        record_language_change(
            &mut transaction,
            article.id,
            &article.language,
            language,
            actor,
        )
        .await?;
    }
    repository::insert_address_change(
        &mut transaction,
        &NewAddressChange {
            id: ArticleAddressChangeId::generate(),
            article: &article,
            language,
            slug,
            claims_address,
            reason: requested
                .slug
                .filter(|_| changes_slug)
                .map(|change| &change.reason),
            actor,
        },
    )
    .await?;
    transaction.commit().await?;
    Ok(())
}

pub async fn list_article_address_changes(
    db: &PgPool,
    article: &ArticleLookup,
    before: Option<ArticleAddressChangeId>,
    page_size: PageSize,
) -> Result<ArticleAddressChangePage, FindArticleError> {
    let mut connection = db.acquire().await?;
    let article = find_article_head(&mut connection, article)
        .await?
        .ok_or(FindArticleError::NotFound)?;
    let rows = repository::list_address_changes(
        &mut connection,
        article.id,
        before,
        fetch_limit(page_size),
    )
    .await?;
    let mut changes = rows
        .into_iter()
        .map(ArticleAddressChange::try_from)
        .collect::<Result<Vec<_>, _>>()?;
    let next_cursor = truncate_to_page(&mut changes, page_size).map(|change| change.id);
    Ok(ArticleAddressChangePage {
        article_id: article.id,
        language: ContentLanguage::from_stored(&article.language),
        slug: article.slug,
        changes,
        next_cursor,
    })
}
