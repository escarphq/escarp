// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::PgPool;

use crate::{accounts::IdentityId, moderation::utc_timestamp};

pub(crate) async fn find_exported_read_marker(
    pool: &PgPool,
    account: IdentityId,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(concat!(
        "SELECT ",
        utc_timestamp!("read_created_at"),
        " FROM notification_reads WHERE identity_id = $1"
    ))
    .bind(account)
    .fetch_optional(pool)
    .await
}
