// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use serde::Serialize;

use super::catalog::{Badge, BadgeCategory};
use crate::accounts::IdentityId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldBadge {
    pub badge: Badge,
    pub awarded_at: Option<String>,
    pub expires_at: Option<String>,
    pub featured: bool,
}

impl HeldBadge {
    pub fn shown_with_name(&self) -> bool {
        self.badge.is_official() || self.featured
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct PublicBadge {
    id: Badge,
    name: &'static str,
    description: &'static str,
    category: BadgeCategory,
    shown_with_name: bool,
}

impl From<&HeldBadge> for PublicBadge {
    fn from(held: &HeldBadge) -> Self {
        Self {
            id: held.badge,
            name: held.badge.name(),
            description: held.badge.description(),
            category: held.badge.category(),
            shown_with_name: held.shown_with_name(),
        }
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct OwnBadge {
    id: Badge,
    name: &'static str,
    description: &'static str,
    category: BadgeCategory,
    awarded_at: Option<String>,
    expires_at: Option<String>,
    selectable: bool,
    shown_with_name: bool,
}

impl From<HeldBadge> for OwnBadge {
    fn from(held: HeldBadge) -> Self {
        let shown_with_name = held.shown_with_name();
        Self {
            id: held.badge,
            name: held.badge.name(),
            description: held.badge.description(),
            category: held.badge.category(),
            awarded_at: held.awarded_at,
            expires_at: held.expires_at,
            selectable: !held.badge.is_official(),
            shown_with_name,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeOrigin {
    Administrator(IdentityId),
    System,
}

impl BadgeOrigin {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Administrator(_) => "administrator",
            Self::System => "system",
        }
    }

    pub(super) fn awarded_by(self) -> Option<IdentityId> {
        match self {
            Self::Administrator(identity) => Some(identity),
            Self::System => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BadgeAward {
    pub identity: IdentityId,
    pub badge: Badge,
    pub origin: BadgeOrigin,
    pub valid_for: Option<Duration>,
    pub note: Option<String>,
}

#[derive(Debug, Clone)]
pub struct BadgeRevocation {
    pub identity: IdentityId,
    pub badge: Badge,
    pub revoked_by: IdentityId,
    pub note: String,
}
