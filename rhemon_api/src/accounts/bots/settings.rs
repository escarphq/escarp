// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    collections::HashSet,
    net::IpAddr,
    num::NonZeroUsize,
    sync::{Mutex, PoisonError},
    time::Duration,
};

use serde::Serialize;
use tokio::sync::{Semaphore, SemaphorePermit};

use super::{BotLimits, BotPrincipal, models::CURRENT_BOT_RULES_VERSION};
use crate::{
    accounts::IdentityId,
    config::BotConfig,
    rate_limit::{RateLimited, RateLimiter, RateQuota},
};

const PUBLISHING_WINDOW: Duration = Duration::from_secs(60 * 60);
const STORED_BYTES_WINDOW: Duration = Duration::from_secs(24 * 60 * 60);
const READ_WINDOW: Duration = Duration::from_secs(60);
const READS_PER_BOT: u32 = 300;
const READS_PER_OWNER: u32 = 600;
const SEARCHES_PER_OWNER: u32 = 60;
const REJECTED_TOKENS_PER_CLIENT: u32 = 30;
const REJECTED_TOKEN_WINDOW: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BotPublishingBudget {
    pub creations: u32,
    pub revisions: u32,
    pub window: Duration,
    pub stored_bytes: u64,
    pub stored_bytes_window: Duration,
}

#[derive(Serialize)]
pub(super) struct BotRequestLimits {
    requests: RequestLimits,
    publishing: PublishingLimits,
}

#[derive(Serialize)]
struct RequestLimits {
    per_bot: u32,
    per_owner: u32,
    searches_per_owner: u32,
    window_seconds: u64,
}

#[derive(Serialize)]
struct PublishingLimits {
    creations: u32,
    revisions: u32,
    window_seconds: u64,
    stored_bytes: u64,
    stored_bytes_window_seconds: u64,
    article_cooldown_seconds: u64,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum BotWriteBusy {
    #[error("the bot is already writing, wait for the previous request")]
    BotWriting,
    #[error("too many documents are being written by bots")]
    DocumentWrites,
    #[error("bots cannot write documents on this server")]
    DocumentWritesUnavailable,
}

pub struct BotSettings {
    pub(crate) limits: BotLimits,
    pub(crate) publishing: BotPublishingBudget,
    pub(crate) article_cooldown: Duration,
    rules_version: Option<&'static str>,
    reads: RateLimiter<IdentityId>,
    owner_reads: RateLimiter<IdentityId>,
    owner_searches: RateLimiter<IdentityId>,
    rejected_tokens: RateLimiter,
    document_writes: Semaphore,
    document_write_share: usize,
    writing_bots: Mutex<HashSet<IdentityId>>,
}

impl BotSettings {
    pub fn new(config: &BotConfig, document_write_concurrency: NonZeroUsize) -> Self {
        let document_write_share = document_write_concurrency.get() / 2;
        Self {
            limits: BotLimits {
                bots_per_owner: i64::from(config.bots_per_account),
                ..BotLimits::default()
            },
            publishing: BotPublishingBudget {
                creations: config.article_creation_limit,
                revisions: config.publish_limit,
                window: PUBLISHING_WINDOW,
                stored_bytes: config.snapshot_quota_bytes,
                stored_bytes_window: STORED_BYTES_WINDOW,
            },
            article_cooldown: config.article_cooldown,
            rules_version: CURRENT_BOT_RULES_VERSION,
            reads: RateLimiter::new(READS_PER_BOT, READ_WINDOW),
            owner_reads: RateLimiter::new(READS_PER_OWNER, READ_WINDOW),
            owner_searches: RateLimiter::new(SEARCHES_PER_OWNER, READ_WINDOW),
            rejected_tokens: RateLimiter::new(REJECTED_TOKENS_PER_CLIENT, REJECTED_TOKEN_WINDOW),
            document_writes: Semaphore::new(document_write_share),
            document_write_share,
            writing_bots: Mutex::new(HashSet::new()),
        }
    }

    pub fn with_rules_version(mut self, rules_version: Option<&'static str>) -> Self {
        self.rules_version = rules_version;
        self
    }

    pub(crate) fn rules_version(&self) -> Option<&'static str> {
        self.rules_version
    }

    pub fn accepts_document_writes(&self) -> bool {
        self.document_write_share > 0
    }

    pub(super) fn describe_limits(&self) -> BotRequestLimits {
        BotRequestLimits {
            requests: RequestLimits {
                per_bot: READS_PER_BOT,
                per_owner: READS_PER_OWNER,
                searches_per_owner: SEARCHES_PER_OWNER,
                window_seconds: READ_WINDOW.as_secs(),
            },
            publishing: PublishingLimits {
                creations: self.publishing.creations,
                revisions: self.publishing.revisions,
                window_seconds: self.publishing.window.as_secs(),
                stored_bytes: self.publishing.stored_bytes,
                stored_bytes_window_seconds: self.publishing.stored_bytes_window.as_secs(),
                article_cooldown_seconds: self.article_cooldown.as_secs(),
            },
        }
    }

    pub(super) fn check_rejected_tokens(&self, client: IpAddr) -> Result<(), RateLimited> {
        self.rejected_tokens.check_request(client)
    }

    pub(super) fn record_rejected_token(&self, client: IpAddr) {
        if self.rejected_tokens.record_request(client).is_err() {
            tracing::debug!("bot token rejections from a client reached their limit");
        }
    }

    pub(super) fn record_request(
        &self,
        principal: &BotPrincipal,
        search: bool,
    ) -> Result<RateQuota, RateLimited> {
        let bot = self.reads.record_key_with_quota(principal.bot)?;
        let owner = self.owner_reads.record_key_with_quota(principal.owner)?;
        let quota = tighter(bot, owner);
        if !search {
            return Ok(quota);
        }
        let searches = self.owner_searches.record_key_with_quota(principal.owner)?;
        Ok(tighter(quota, searches))
    }

    pub(crate) fn begin_write(&self, bot: IdentityId) -> Result<BotWrite<'_>, BotWriteBusy> {
        if !self.accepts_document_writes() {
            return Err(BotWriteBusy::DocumentWritesUnavailable);
        }
        let mut writing = self
            .writing_bots
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if !writing.insert(bot) {
            return Err(BotWriteBusy::BotWriting);
        }
        Ok(BotWrite {
            settings: self,
            bot,
        })
    }
}

fn tighter(first: RateQuota, second: RateQuota) -> RateQuota {
    if second.remaining < first.remaining {
        second
    } else {
        first
    }
}

pub(crate) struct BotWrite<'a> {
    settings: &'a BotSettings,
    bot: IdentityId,
}

impl BotWrite<'_> {
    pub(crate) fn begin_document_write(&self) -> Result<SemaphorePermit<'_>, BotWriteBusy> {
        self.settings
            .document_writes
            .try_acquire()
            .map_err(|_| BotWriteBusy::DocumentWrites)
    }
}

impl Drop for BotWrite<'_> {
    fn drop(&mut self) {
        self.settings
            .writing_bots
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.bot);
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    fn settings(document_write_concurrency: usize) -> BotSettings {
        BotSettings::new(
            &BotConfig::default(),
            NonZeroUsize::new(document_write_concurrency).unwrap(),
        )
    }

    fn bot() -> IdentityId {
        IdentityId::from_uuid(Uuid::now_v7())
    }

    #[test]
    fn leaves_the_only_document_write_to_people() {
        let settings = settings(1);

        assert!(!settings.accepts_document_writes());
        assert!(matches!(
            settings.begin_write(bot()),
            Err(BotWriteBusy::DocumentWritesUnavailable)
        ));
    }

    #[test]
    fn gives_bots_at_most_half_of_the_document_writes() {
        for (concurrency, share) in [(2, 1), (3, 1), (4, 2), (5, 2)] {
            let settings = settings(concurrency);
            let writes: Vec<_> = (0..share)
                .map(|_| settings.begin_write(bot()).unwrap())
                .collect();
            let permits: Vec<_> = writes
                .iter()
                .map(|write| write.begin_document_write().unwrap())
                .collect();
            let extra = settings.begin_write(bot()).unwrap();

            assert!(matches!(
                extra.begin_document_write(),
                Err(BotWriteBusy::DocumentWrites)
            ));
            drop(permits);
            assert!(extra.begin_document_write().is_ok());
        }
    }
}
