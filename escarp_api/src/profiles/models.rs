// SPDX-License-Identifier: AGPL-3.0-only

use crate::identities::IdentityId;

/// Profile information that may be shown to anyone.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct PublicProfile {
    pub id: IdentityId,
    pub username: String,
    pub display_name: String,
}
