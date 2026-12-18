// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;

use sqlx::PgPool;

use crate::{
    accounts::AuthState,
    client_ip::TrustedProxies,
    config::{EmailVerificationConfig, RegistrationConfig},
    mail::Mailer,
};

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
        email_verification: &EmailVerificationConfig,
        trusted_proxies: TrustedProxies,
        mailer: Option<Mailer>,
    ) -> Self {
        Self {
            auth: Arc::new(AuthState::new(
                &db,
                registration,
                email_verification,
                mailer,
            )),
            db,
            trusted_proxies: Arc::new(trusted_proxies),
        }
    }
}
