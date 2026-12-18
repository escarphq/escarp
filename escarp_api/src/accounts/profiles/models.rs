// SPDX-License-Identifier: AGPL-3.0-only

use crate::accounts::IdentityId;

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct PublicProfile {
    pub id: IdentityId,
    pub username: String,
    pub display_name: String,
}
