// SPDX-License-Identifier: AGPL-3.0-only

mod export;
mod handlers;
mod models;
mod repository;
mod service;
mod token;
mod validation;

use std::time::Duration;

pub(crate) use export::{list_exported_bot_tokens, list_exported_bots};
pub(super) use handlers::routes;
pub use models::{BotCapability, BotState, PublicBot};
pub use service::BotLimits;
pub(super) use service::{OwnerCredentialChange, find_public_bot, revoke_owner_bot_tokens};

const CREATION_LIMIT_RETRY_AFTER: Duration = Duration::from_secs(60 * 60);

#[derive(Debug, Default)]
pub struct BotSettings {
    pub(crate) limits: BotLimits,
}

impl BotSettings {
    pub fn new(limits: BotLimits) -> Self {
        Self { limits }
    }
}
