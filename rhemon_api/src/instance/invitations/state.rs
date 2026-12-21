// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use crate::{
    accounts::IdentityId,
    rate_limit::{RateLimited, RateLimiter},
};

const CREATIONS_PER_ACCOUNT: u32 = 60;
const CREATION_WINDOW: Duration = Duration::from_secs(10 * 60);

pub(crate) struct InvitationState {
    pub(super) public_app_url: String,
    creations: RateLimiter<IdentityId>,
}

impl InvitationState {
    pub(crate) fn new(public_app_url: &str) -> Self {
        Self {
            public_app_url: public_app_url.to_owned(),
            creations: RateLimiter::new(CREATIONS_PER_ACCOUNT, CREATION_WINDOW),
        }
    }

    pub(super) fn record_creation(&self, account: IdentityId) -> Result<(), RateLimited> {
        self.creations.record_key(account)
    }
}
