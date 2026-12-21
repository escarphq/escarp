// SPDX-License-Identifier: AGPL-3.0-only

mod catalog;
mod export;
mod handlers;
mod models;
mod repository;
mod service;

pub use catalog::{Badge, BadgeCategory};
pub(crate) use export::list_exported_badges;
pub(crate) use handlers::routes;
pub(crate) use models::PublicBadge;
pub use models::{BadgeAward, BadgeOrigin, BadgeRevocation, HeldBadge};
pub use service::{AwardBadgeError, RevokeBadgeError, award_badge, list_held_badges, revoke_badge};
