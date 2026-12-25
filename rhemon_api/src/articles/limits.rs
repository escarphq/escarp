// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use sqlx::{PgConnection, PgPool};
use tokio::sync::{Semaphore, SemaphorePermit};

use super::{
    ArticleId,
    repository::{self, PublishingUsage},
};
use crate::{
    accounts::{
        AccountRestricted, BotCapability, BotPrincipal, BotPublicationError, BotPublishingBudget,
        BotSettings, ContributionError, IdentityId, confirm_bot_publication, list_owner_bot_ids,
        require_unrestricted,
    },
    config::ArticleConfig,
    rate_limit::{RateLimited, RateLimiter},
};

const ADDRESS_CHANGE_ATTEMPTS_PER_ACCOUNT: u32 = 120;
const ADDRESS_CHANGE_ATTEMPT_WINDOW: Duration = Duration::from_secs(10 * 60);
const COMMENT_CREATION_ATTEMPTS_PER_ACCOUNT: u32 = 60;
const COMMENT_CREATION_ATTEMPT_WINDOW: Duration = Duration::from_secs(10 * 60);
const COMMENT_EDITS_PER_ACCOUNT: u32 = 30;
const COMMENT_EDIT_WINDOW: Duration = Duration::from_secs(10 * 60);
const TEXT_KIND_CHANGE_ATTEMPTS_PER_ACCOUNT: u32 = 120;
const TEXT_KIND_CHANGE_ATTEMPT_WINDOW: Duration = Duration::from_secs(10 * 60);
const TRANSLATION_LINK_ATTEMPTS_PER_ACCOUNT: u32 = 120;
const TRANSLATION_LINK_ATTEMPT_WINDOW: Duration = Duration::from_secs(10 * 60);
const WATCHLIST_CHANGE_ATTEMPTS_PER_ACCOUNT: u32 = 120;
const WATCHLIST_CHANGE_ATTEMPT_WINDOW: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishingLimits {
    pub creations: u32,
    pub revisions: u32,
    pub window: Duration,
    pub stored_bytes: u64,
    pub stored_bytes_window: Duration,
}

impl From<&ArticleConfig> for PublishingLimits {
    fn from(config: &ArticleConfig) -> Self {
        Self {
            creations: config.creation_limit,
            revisions: config.publish_limit,
            window: config.limit_window,
            stored_bytes: config.snapshot_quota_bytes,
            stored_bytes_window: config.snapshot_quota_window,
        }
    }
}

impl From<&BotPublishingBudget> for PublishingLimits {
    fn from(budget: &BotPublishingBudget) -> Self {
        Self {
            creations: budget.creations,
            revisions: budget.revisions,
            window: budget.window,
            stored_bytes: budget.stored_bytes,
            stored_bytes_window: budget.stored_bytes_window,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Publication {
    Article,
    Revision,
}

impl Publication {
    fn required_capability(self) -> BotCapability {
        match self {
            Self::Article => BotCapability::ArticlesCreate,
            Self::Revision => BotCapability::ArticlesEdit,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Publisher<'a> {
    Account {
        author: IdentityId,
        limits: &'a PublishingLimits,
    },
    Bot {
        principal: &'a BotPrincipal,
        settings: &'a BotSettings,
    },
}

impl Publisher<'_> {
    pub(crate) fn author(&self) -> IdentityId {
        match self {
            Self::Account { author, .. } => *author,
            Self::Bot { principal, .. } => principal.bot,
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("the bots of this account edited the article recently")]
pub struct ArticleCooldown {
    pub retry_after: Duration,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum PublisherError {
    #[error(transparent)]
    Allowance(#[from] PublishingAllowanceError),
    #[error(transparent)]
    Bot(#[from] BotPublicationError),
}

impl From<sqlx::Error> for PublisherError {
    fn from(error: sqlx::Error) -> Self {
        Self::Allowance(error.into())
    }
}

impl From<ContributionError> for PublisherError {
    fn from(error: ContributionError) -> Self {
        Self::Allowance(error.into())
    }
}

#[derive(Debug, thiserror::Error)]
#[error("the account has reached its publishing limit")]
pub struct PublishingLimitExceeded {
    pub retry_after: Duration,
}

#[derive(Debug, thiserror::Error)]
pub enum PublishingAllowanceError {
    #[error(transparent)]
    LimitExceeded(#[from] PublishingLimitExceeded),
    #[error(transparent)]
    AccountRestricted(#[from] AccountRestricted),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<ContributionError> for PublishingAllowanceError {
    fn from(error: ContributionError) -> Self {
        match error {
            ContributionError::Restricted(restricted) => restricted.into(),
            ContributionError::Database(error) => Self::Database(error),
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("too many documents are being written")]
pub(crate) struct DocumentWritesBusy;

pub struct ArticleState {
    pub(crate) limits: PublishingLimits,
    document_writes: Semaphore,
    address_changes: RateLimiter<IdentityId>,
    comment_creations: RateLimiter<IdentityId>,
    comment_edits: RateLimiter<IdentityId>,
    text_kind_changes: RateLimiter<IdentityId>,
    translation_links: RateLimiter<IdentityId>,
    watchlist_changes: RateLimiter<IdentityId>,
}

impl ArticleState {
    pub fn new(config: &ArticleConfig) -> Self {
        Self {
            limits: PublishingLimits::from(config),
            document_writes: Semaphore::new(config.document_write_concurrency.get()),
            address_changes: RateLimiter::new(
                ADDRESS_CHANGE_ATTEMPTS_PER_ACCOUNT,
                ADDRESS_CHANGE_ATTEMPT_WINDOW,
            ),
            comment_creations: RateLimiter::new(
                COMMENT_CREATION_ATTEMPTS_PER_ACCOUNT,
                COMMENT_CREATION_ATTEMPT_WINDOW,
            ),
            comment_edits: RateLimiter::new(COMMENT_EDITS_PER_ACCOUNT, COMMENT_EDIT_WINDOW),
            text_kind_changes: RateLimiter::new(
                TEXT_KIND_CHANGE_ATTEMPTS_PER_ACCOUNT,
                TEXT_KIND_CHANGE_ATTEMPT_WINDOW,
            ),
            translation_links: RateLimiter::new(
                TRANSLATION_LINK_ATTEMPTS_PER_ACCOUNT,
                TRANSLATION_LINK_ATTEMPT_WINDOW,
            ),
            watchlist_changes: RateLimiter::new(
                WATCHLIST_CHANGE_ATTEMPTS_PER_ACCOUNT,
                WATCHLIST_CHANGE_ATTEMPT_WINDOW,
            ),
        }
    }

    pub(super) fn record_address_change(&self, account: IdentityId) -> Result<(), RateLimited> {
        self.address_changes.record_key(account)
    }

    pub(super) fn record_comment_creation(&self, account: IdentityId) -> Result<(), RateLimited> {
        self.comment_creations.record_key(account)
    }

    pub(super) fn record_comment_edit(&self, account: IdentityId) -> Result<(), RateLimited> {
        self.comment_edits.record_key(account)
    }

    pub(super) fn record_text_kind_change(&self, account: IdentityId) -> Result<(), RateLimited> {
        self.text_kind_changes.record_key(account)
    }

    pub(super) fn record_translation_link(&self, account: IdentityId) -> Result<(), RateLimited> {
        self.translation_links.record_key(account)
    }

    pub(super) fn record_watchlist_change(&self, account: IdentityId) -> Result<(), RateLimited> {
        self.watchlist_changes.record_key(account)
    }

    pub(crate) fn begin_document_write(&self) -> Result<SemaphorePermit<'_>, DocumentWritesBusy> {
        self.document_writes
            .try_acquire()
            .map_err(|_| DocumentWritesBusy)
    }
}

pub async fn check_publishing_allowance(
    db: &PgPool,
    author: IdentityId,
    publication: Publication,
    limits: &PublishingLimits,
) -> Result<(), PublishingAllowanceError> {
    let mut connection = db.acquire().await?;
    let usage = repository::find_publishing_usage(&mut connection, &[author], limits).await?;
    check_usage(&usage, publication, 0, limits)?;
    Ok(())
}

pub(crate) async fn check_bot_publishing_allowance(
    db: &PgPool,
    principal: &BotPrincipal,
    settings: &BotSettings,
    publication: Publication,
) -> Result<(), PublishingAllowanceError> {
    let mut connection = db.acquire().await?;
    let bots = list_owner_bot_ids(&mut connection, principal.owner).await?;
    let limits = PublishingLimits::from(&settings.publishing);
    let usage = repository::find_publishing_usage(&mut connection, &bots, &limits).await?;
    check_usage(&usage, publication, 0, &limits)?;
    Ok(())
}

pub(super) async fn lock_contributor(
    connection: &mut PgConnection,
    author: IdentityId,
) -> Result<(), ContributionError> {
    repository::lock_author_publications(&mut *connection, author).await?;
    require_unrestricted(connection, author).await
}

pub(super) async fn reserve_publication(
    connection: &mut PgConnection,
    author: IdentityId,
    publication: Publication,
    document_bytes: u64,
    limits: &PublishingLimits,
) -> Result<(), PublishingAllowanceError> {
    lock_contributor(&mut *connection, author).await?;
    let usage = repository::find_publishing_usage(connection, &[author], limits).await?;
    check_usage(&usage, publication, document_bytes, limits)?;
    Ok(())
}

pub(super) async fn reserve_publisher(
    connection: &mut PgConnection,
    publisher: Publisher<'_>,
    publication: Publication,
    document_bytes: u64,
) -> Result<(), PublisherError> {
    match publisher {
        Publisher::Account { author, limits } => {
            reserve_publication(connection, author, publication, document_bytes, limits).await?;
        }
        Publisher::Bot {
            principal,
            settings,
        } => {
            confirm_bot_publication(
                &mut *connection,
                principal,
                publication.required_capability(),
                settings.rules_version(),
            )
            .await?;
            lock_contributor(&mut *connection, principal.owner).await?;
            require_unrestricted(&mut *connection, principal.bot).await?;
            let bots = list_owner_bot_ids(&mut *connection, principal.owner).await?;
            let limits = PublishingLimits::from(&settings.publishing);
            let usage = repository::find_publishing_usage(connection, &bots, &limits).await?;
            check_usage(&usage, publication, document_bytes, &limits)
                .map_err(PublishingAllowanceError::from)?;
        }
    }
    Ok(())
}

pub(super) async fn find_article_cooldown(
    connection: &mut PgConnection,
    publisher: Publisher<'_>,
    article: ArticleId,
) -> Result<Option<ArticleCooldown>, sqlx::Error> {
    let Publisher::Bot {
        principal,
        settings,
    } = publisher
    else {
        return Ok(None);
    };
    let bots = list_owner_bot_ids(&mut *connection, principal.owner).await?;
    let Some(seconds) = repository::find_seconds_since_edit_by(connection, article, &bots).await?
    else {
        return Ok(None);
    };
    let elapsed = Duration::try_from_secs_f64(seconds.max(0.0)).unwrap_or(Duration::ZERO);
    Ok(settings
        .article_cooldown
        .checked_sub(elapsed)
        .filter(|retry_after| !retry_after.is_zero())
        .map(|retry_after| ArticleCooldown { retry_after }))
}

fn check_usage(
    usage: &PublishingUsage,
    publication: Publication,
    document_bytes: u64,
    limits: &PublishingLimits,
) -> Result<(), PublishingLimitExceeded> {
    if publication == Publication::Article && usage.creations >= i64::from(limits.creations) {
        return Err(exceeded(usage.creations_reset_seconds, limits.window));
    }
    if usage.revisions >= i64::from(limits.revisions) {
        return Err(exceeded(usage.revisions_reset_seconds, limits.window));
    }
    let stored_bytes = u64::try_from(usage.stored_bytes)
        .unwrap_or(0)
        .saturating_add(document_bytes);
    if stored_bytes > limits.stored_bytes {
        return Err(exceeded(
            usage.stored_bytes_reset_seconds,
            limits.stored_bytes_window,
        ));
    }
    Ok(())
}

fn exceeded(reset_seconds: Option<f64>, window: Duration) -> PublishingLimitExceeded {
    let retry_after = reset_seconds
        .and_then(|seconds| Duration::try_from_secs_f64(seconds.max(0.0)).ok())
        .unwrap_or(window);
    PublishingLimitExceeded { retry_after }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use super::*;

    const LIMITS: PublishingLimits = PublishingLimits {
        creations: 2,
        revisions: 5,
        window: Duration::from_secs(3600),
        stored_bytes: 1000,
        stored_bytes_window: Duration::from_secs(86_400),
    };

    fn usage(creations: i64, revisions: i64, stored_bytes: i64) -> PublishingUsage {
        PublishingUsage {
            creations,
            revisions,
            stored_bytes,
            creations_reset_seconds: Some(10.0),
            revisions_reset_seconds: Some(20.0),
            stored_bytes_reset_seconds: Some(30.0),
        }
    }

    fn retry_after(result: Result<(), PublishingLimitExceeded>) -> Option<Duration> {
        result.err().map(|exceeded| exceeded.retry_after)
    }

    #[test]
    fn limits_article_creations_separately_from_revisions() {
        let at_creation_limit = usage(2, 2, 0);

        assert_eq!(
            retry_after(check_usage(
                &at_creation_limit,
                Publication::Article,
                0,
                &LIMITS
            )),
            Some(Duration::from_secs(10))
        );
        assert!(check_usage(&at_creation_limit, Publication::Revision, 0, &LIMITS).is_ok());
    }

    #[test]
    fn limits_revisions_of_every_kind() {
        let at_revision_limit = usage(0, 5, 0);

        for publication in [Publication::Article, Publication::Revision] {
            assert_eq!(
                retry_after(check_usage(&at_revision_limit, publication, 0, &LIMITS)),
                Some(Duration::from_secs(20))
            );
        }
    }

    #[test]
    fn counts_the_new_document_against_the_stored_bytes() {
        let stored = usage(0, 0, 900);

        assert!(check_usage(&stored, Publication::Revision, 100, &LIMITS).is_ok());
        assert_eq!(
            retry_after(check_usage(&stored, Publication::Revision, 101, &LIMITS)),
            Some(Duration::from_secs(30))
        );
    }

    #[test]
    fn falls_back_to_the_window_without_a_reset_time() {
        let empty = PublishingUsage {
            stored_bytes_reset_seconds: None,
            ..usage(0, 0, 0)
        };

        assert_eq!(
            retry_after(check_usage(&empty, Publication::Revision, 1001, &LIMITS)),
            Some(LIMITS.stored_bytes_window)
        );
    }

    #[test]
    fn rejects_document_writes_beyond_the_concurrency() {
        let state = ArticleState::new(&ArticleConfig {
            document_write_concurrency: NonZeroUsize::MIN,
            ..ArticleConfig::default()
        });

        let permit = state.begin_document_write().unwrap();
        assert!(state.begin_document_write().is_err());
        drop(permit);
        assert!(state.begin_document_write().is_ok());
    }
}
