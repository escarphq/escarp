// SPDX-License-Identifier: AGPL-3.0-only

mod authentication;
mod export;
mod handlers;
mod models;
mod moderation;
mod principal;
mod repository;
mod routes;
mod service;
mod settings;
mod token;
mod validation;

use std::time::Duration;

pub(crate) use authentication::{Contributor, authenticate_bots};
pub(crate) use export::{
    list_exported_bot_capability_grants, list_exported_bot_capability_requests,
    list_exported_bot_tokens, list_exported_bots,
};
pub(super) use handlers::routes;
pub use models::{BotCapability, BotState, PublicBot};
pub use principal::{BotPrincipal, BotPublicationError};
pub(crate) use principal::{confirm_bot_publication, list_owner_bot_ids};
pub use service::BotLimits;
pub(super) use service::{OwnerCredentialChange, find_public_bot, revoke_owner_bot_tokens};
pub(crate) use settings::BotWrite;
pub use settings::{BotPublishingBudget, BotSettings};

const CREATION_LIMIT_RETRY_AFTER: Duration = Duration::from_secs(60 * 60);
