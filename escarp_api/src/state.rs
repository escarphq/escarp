// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;

use sqlx::PgPool;

use crate::{accounts::AuthState, client_ip::TrustedProxies, config::RegistrationConfig};

#[derive(Clone)]
pub struct AppState {
    pub(crate) db: PgPool,
    pub(crate) auth: Arc<AuthState>,
    pub(crate) trusted_proxies: Arc<TrustedProxies>,
}

impl AppState {
    pub fn new(
        db: PgPool,
        registration: &RegistrationConfig,
        trusted_proxies: TrustedProxies,
    ) -> Self {
        Self {
            db,
            auth: Arc::new(AuthState::new(registration)),
            trusted_proxies: Arc::new(trusted_proxies),
        }
    }
}
