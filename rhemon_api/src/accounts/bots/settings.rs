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

use super::{BotLimits, BotPrincipal};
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
const DEFAULT_DOCUMENT_WRITE_CONCURRENCY: usize = 2;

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
}

pub struct BotSettings {
    pub(crate) limits: BotLimits,
    pub(crate) publishing: BotPublishingBudget,
    pub(crate) article_cooldown: Duration,
    reads: RateLimiter<IdentityId>,
    owner_reads: RateLimiter<IdentityId>,
    owner_searches: RateLimiter<IdentityId>,
    rejected_tokens: RateLimiter,
    document_writes: Semaphore,
    writing_bots: Mutex<HashSet<IdentityId>>,
}

impl Default for BotSettings {
    fn default() -> Self {
        Self::new(
            &BotConfig::default(),
            NonZeroUsize::new(DEFAULT_DOCUMENT_WRITE_CONCURRENCY).unwrap_or(NonZeroUsize::MIN),
        )
    }
}

impl BotSettings {
    pub fn new(config: &BotConfig, document_write_concurrency: NonZeroUsize) -> Self {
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
            reads: RateLimiter::new(READS_PER_BOT, READ_WINDOW),
            owner_reads: RateLimiter::new(READS_PER_OWNER, READ_WINDOW),
            owner_searches: RateLimiter::new(SEARCHES_PER_OWNER, READ_WINDOW),
            rejected_tokens: RateLimiter::new(REJECTED_TOKENS_PER_CLIENT, REJECTED_TOKEN_WINDOW),
            document_writes: Semaphore::new((document_write_concurrency.get() / 2).max(1)),
            writing_bots: Mutex::new(HashSet::new()),
        }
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
