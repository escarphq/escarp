// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use super::crypto::ReportEncryptionKey;
use crate::{accounts::AllowedOrigin, config::ReportConfig, rate_limit::RateLimiter};

const CLIENT_LIMIT: u32 = 5;
const GLOBAL_LIMIT: u32 = 100;
const LIMIT_WINDOW: Duration = Duration::from_secs(3600);

pub(crate) struct ReportState {
    pub(super) email: Option<String>,
    pub(super) url: Option<String>,
    pub(super) key: Option<ReportEncryptionKey>,
    pub(super) origin: AllowedOrigin,
    pub(super) client_limiter: RateLimiter,
    pub(super) global_limiter: RateLimiter<()>,
}

impl ReportState {
    pub(crate) fn new(config: &ReportConfig, origin: AllowedOrigin) -> Self {
        Self {
            email: config
                .email
                .as_ref()
                .map(|email| email.normalized().to_owned()),
            url: config.url.as_ref().map(|url| url.as_str().to_owned()),
            key: config.encryption_key.clone(),
            origin,
            client_limiter: RateLimiter::new(CLIENT_LIMIT, LIMIT_WINDOW),
            global_limiter: RateLimiter::new(GLOBAL_LIMIT, LIMIT_WINDOW),
        }
    }

    pub(crate) fn origin(&self) -> AllowedOrigin {
        self.origin.clone()
    }
}
