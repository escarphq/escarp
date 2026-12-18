// SPDX-License-Identifier: AGPL-3.0-only

use sqlx::PgPool;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
}
