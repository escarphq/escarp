// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::PgPool;

use super::{InstanceAccess, is_admitted, read_settings};
use crate::accounts::IdentityId;

pub(crate) async fn may_read_content(
    pool: &PgPool,
    visitor: Option<IdentityId>,
) -> Result<bool, sqlx::Error> {
    if read_settings(pool).await?.access == InstanceAccess::Public {
        return Ok(true);
    }
    match visitor {
        Some(identity) => is_admitted(pool, identity).await,
        None => Ok(false),
    }
}
