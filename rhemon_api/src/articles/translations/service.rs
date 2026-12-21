// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    TranslationLinkLimitExceeded,
    limits::check_link_changes,
    repository::{self, GroupedArticleRow, TranslationRow},
};
use crate::{
    accounts::{AccountRestricted, ContributionError, IdentityId},
    articles::{
        ArticleId, ArticleLookup, ArticleProtected, EditArticleError, FindArticleError, RevisionId,
        TextKind,
        limits::lock_contributor,
        protections::{require_editable, require_translations_editable},
        repository::find_article_head,
    },
    content_language::ContentLanguage,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TranslationAction {
    Translated,
    Linked,
    Unlinked,
}

impl TranslationAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Translated => "translated",
            Self::Linked => "linked",
            Self::Unlinked => "unlinked",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "translated" => Some(Self::Translated),
            "linked" => Some(Self::Linked),
            "unlinked" => Some(Self::Unlinked),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranslatedArticle {
    pub article_id: ArticleId,
    pub language: ContentLanguage,
    pub slug: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleTranslations {
    pub group_id: Option<Uuid>,
    pub requested: TranslatedArticle,
    pub translations: Vec<TranslatedArticle>,
}

#[derive(Debug, thiserror::Error)]
pub enum LinkTranslationError {
    #[error("the article does not exist")]
    NotFound,
    #[error("the article to link does not exist")]
    UnknownArticle,
    #[error("an article cannot be linked to itself")]
    SameArticle,
    #[error("an article needs a language before it can be linked")]
    LanguageRequired { article: ArticleId },
    #[error("an article in this language is already linked")]
    TranslationExists { article: ArticleId },
    #[error("both articles are already linked to other translations")]
    GroupsDiffer,
    #[error("the account has linked or unlinked too many articles")]
    LimitExceeded(TranslationLinkLimitExceeded),
    #[error(transparent)]
    AccountRestricted(#[from] AccountRestricted),
    #[error(transparent)]
    ArticleProtected(#[from] ArticleProtected),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<EditArticleError> for LinkTranslationError {
    fn from(error: EditArticleError) -> Self {
        match error {
            EditArticleError::Protected(protected) => protected.into(),
            EditArticleError::Database(error) => Self::Database(error),
        }
    }
}

impl From<ContributionError> for LinkTranslationError {
    fn from(error: ContributionError) -> Self {
        match error {
            ContributionError::Restricted(restricted) => restricted.into(),
            ContributionError::Database(error) => Self::Database(error),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum UnlinkTranslationError {
    #[error("the article does not exist")]
    NotFound,
    #[error("the article has been linked to other translations")]
    GroupConflict,
    #[error("the account has linked or unlinked too many articles")]
    LimitExceeded(TranslationLinkLimitExceeded),
    #[error(transparent)]
    AccountRestricted(#[from] AccountRestricted),
    #[error(transparent)]
    ArticleProtected(#[from] ArticleProtected),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<EditArticleError> for UnlinkTranslationError {
    fn from(error: EditArticleError) -> Self {
        match error {
            EditArticleError::Protected(protected) => protected.into(),
            EditArticleError::Database(error) => Self::Database(error),
        }
    }
}

impl From<ContributionError> for UnlinkTranslationError {
    fn from(error: ContributionError) -> Self {
        match error {
            ContributionError::Restricted(restricted) => restricted.into(),
            ContributionError::Database(error) => Self::Database(error),
        }
    }
}

pub(in crate::articles) struct TranslationSourceArticle {
    pub(in crate::articles) id: ArticleId,
    language: ContentLanguage,
    group: Option<Uuid>,
    pub(in crate::articles) text_kind: TextKind,
}

struct GroupedArticle {
    id: ArticleId,
    language: ContentLanguage,
    group: Option<Uuid>,
    has_translations: bool,
}

pub async fn list_article_translations(
    db: &PgPool,
    article: &ArticleLookup,
) -> Result<ArticleTranslations, FindArticleError> {
    let rows = repository::list_translations(db, article).await?;
    let group = rows.iter().find_map(|row| row.translation_group_id);
    let group_id = group.filter(|_| rows.len() > 1);
    let mut requested = None;
    let mut translations = Vec::with_capacity(rows.len());
    for row in rows {
        let is_requested = row.requested;
        let translation = TranslatedArticle::from(row);
        if is_requested {
            requested = Some(translation.clone());
        }
        translations.push(translation);
    }
    translations.sort_unstable_by_key(|translation| translation.language.as_str());
    Ok(ArticleTranslations {
        group_id,
        requested: requested.ok_or(FindArticleError::NotFound)?,
        translations,
    })
}

impl From<TranslationRow> for TranslatedArticle {
    fn from(row: TranslationRow) -> Self {
        Self {
            article_id: row.article_id,
            language: ContentLanguage::from_stored(&row.language),
            slug: row.slug,
            title: row.title,
        }
    }
}

pub async fn link_article_translation(
    db: &PgPool,
    article: &ArticleLookup,
    other: ArticleId,
    actor: IdentityId,
) -> Result<(), LinkTranslationError> {
    let mut transaction = db.begin().await?;
    lock_contributor(&mut transaction, actor).await?;
    let article = find_article_head(&mut transaction, article)
        .await?
        .ok_or(LinkTranslationError::NotFound)?
        .id;
    if article == other {
        return Err(LinkTranslationError::SameArticle);
    }
    let (article, other) = lock_linked_articles(&mut transaction, article, other).await?;
    if article.group.is_some() && article.group == other.group {
        return Ok(());
    }
    for linked in [&article, &other] {
        require_editable(&mut transaction, linked.id, actor).await?;
        if let Some(group) = linked.group {
            require_translations_editable(&mut transaction, group, actor).await?;
        }
    }
    if let Some(undetermined) = [&article, &other]
        .into_iter()
        .find(|article| article.language == ContentLanguage::UNDETERMINED)
    {
        return Err(LinkTranslationError::LanguageRequired {
            article: undetermined.id,
        });
    }
    if article.has_translations && other.has_translations {
        return Err(LinkTranslationError::GroupsDiffer);
    }

    let other_joins =
        article.has_translations || (article.group.is_some() && other.group.is_none());
    let (joining, linked) = if other_joins {
        (other, article)
    } else {
        (article, other)
    };
    if let Some(existing) =
        find_conflicting_member(&mut transaction, &linked, joining.language).await?
    {
        return Err(LinkTranslationError::TranslationExists { article: existing });
    }
    check_link_changes(&mut transaction, actor)
        .await?
        .map_err(LinkTranslationError::LimitExceeded)?;
    join_group(
        &mut transaction,
        TranslationAction::Linked,
        joining.id,
        linked.id,
        linked.group,
        actor,
    )
    .await?;
    transaction.commit().await?;
    Ok(())
}

async fn lock_linked_articles(
    connection: &mut PgConnection,
    article: ArticleId,
    other: ArticleId,
) -> Result<(GroupedArticle, GroupedArticle), LinkTranslationError> {
    let mut rows = repository::lock_articles(connection, &[article, other]).await?;
    let groups: Vec<Uuid> = rows
        .iter()
        .filter_map(|row| row.translation_group_id)
        .collect();
    repository::lock_groups(connection, &groups).await?;

    let article = take_row(&mut rows, article).ok_or(LinkTranslationError::NotFound)?;
    let other = take_row(&mut rows, other).ok_or(LinkTranslationError::UnknownArticle)?;
    Ok((
        read_group(connection, article).await?,
        read_group(connection, other).await?,
    ))
}

fn take_row(rows: &mut Vec<GroupedArticleRow>, article: ArticleId) -> Option<GroupedArticleRow> {
    let position = rows.iter().position(|row| row.id == article)?;
    Some(rows.swap_remove(position))
}

async fn read_group(
    connection: &mut PgConnection,
    row: GroupedArticleRow,
) -> Result<GroupedArticle, sqlx::Error> {
    let has_translations = match row.translation_group_id {
        Some(group) => repository::count_members(connection, group).await? > 1,
        None => false,
    };
    Ok(GroupedArticle {
        id: row.id,
        language: ContentLanguage::from_stored(&row.language),
        group: row.translation_group_id,
        has_translations,
    })
}

async fn find_conflicting_member(
    connection: &mut PgConnection,
    linked: &GroupedArticle,
    language: ContentLanguage,
) -> Result<Option<ArticleId>, sqlx::Error> {
    if linked.language == language {
        return Ok(Some(linked.id));
    }
    match linked.group {
        Some(group) => repository::find_member(connection, group, language).await,
        None => Ok(None),
    }
}

async fn join_group(
    connection: &mut PgConnection,
    action: TranslationAction,
    joining: ArticleId,
    linked: ArticleId,
    group: Option<Uuid>,
    actor: IdentityId,
) -> Result<(), sqlx::Error> {
    let group = match group {
        Some(group) => group,
        None => {
            let group = Uuid::now_v7();
            repository::update_group(connection, linked, Some(group)).await?;
            group
        }
    };
    repository::update_group(connection, joining, Some(group)).await?;
    repository::insert_change(connection, group, action, joining, Some(linked), actor).await
}

pub async fn unlink_article_translation(
    db: &PgPool,
    article: &ArticleLookup,
    expected_group: Uuid,
    actor: IdentityId,
) -> Result<(), UnlinkTranslationError> {
    let mut transaction = db.begin().await?;
    lock_contributor(&mut transaction, actor).await?;
    let article = find_article_head(&mut transaction, article)
        .await?
        .ok_or(UnlinkTranslationError::NotFound)?
        .id;
    let row = repository::lock_articles(&mut transaction, &[article])
        .await?
        .pop()
        .ok_or(UnlinkTranslationError::NotFound)?;
    let Some(group) = row.translation_group_id else {
        return Ok(());
    };
    repository::lock_groups(&mut transaction, &[group]).await?;
    if repository::count_members(&mut transaction, group).await? <= 1 {
        return Ok(());
    }
    require_editable(&mut transaction, article, actor).await?;
    require_translations_editable(&mut transaction, group, actor).await?;
    if group != expected_group {
        return Err(UnlinkTranslationError::GroupConflict);
    }
    check_link_changes(&mut transaction, actor)
        .await?
        .map_err(UnlinkTranslationError::LimitExceeded)?;
    repository::update_group(&mut transaction, article, None).await?;
    repository::insert_change(
        &mut transaction,
        group,
        TranslationAction::Unlinked,
        article,
        None,
        actor,
    )
    .await?;
    transaction.commit().await?;
    Ok(())
}

pub(in crate::articles) async fn lock_translation_source(
    connection: &mut PgConnection,
    revision: RevisionId,
) -> Result<TranslationSourceArticle, sqlx::Error> {
    let row = repository::lock_article_of_revision(connection, revision).await?;
    Ok(TranslationSourceArticle {
        id: row.id,
        language: ContentLanguage::from_stored(&row.language),
        group: row.translation_group_id,
        text_kind: TextKind::from_stored(&row.text_kind),
    })
}

pub(in crate::articles) async fn join_source_group(
    connection: &mut PgConnection,
    source: &TranslationSourceArticle,
    article: ArticleId,
    language: ContentLanguage,
    actor: IdentityId,
) -> Result<Option<ArticleId>, sqlx::Error> {
    if source.language == language {
        return Ok(Some(source.id));
    }
    if let Some(group) = source.group
        && let Some(existing) =
            find_article_with_taken_language(connection, group, language).await?
    {
        return Ok(Some(existing));
    }
    join_group(
        connection,
        TranslationAction::Translated,
        article,
        source.id,
        source.group,
        actor,
    )
    .await?;
    Ok(None)
}

pub(in crate::articles) async fn find_article_with_taken_language(
    connection: &mut PgConnection,
    group: Uuid,
    language: ContentLanguage,
) -> Result<Option<ArticleId>, sqlx::Error> {
    repository::lock_groups(connection, &[group]).await?;
    repository::find_member(connection, group, language).await
}
