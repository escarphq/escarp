// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;

use sqlx::PgPool;

use crate::{
    accounts::{AuthState, SessionSettings},
    client_ip::TrustedProxies,
    config::{EmailVerificationConfig, RegistrationConfig, SessionConfig},
    mail::Mailer,
};

#[derive(Clone)]
pub struct AppState {
    pub(crate) db: PgPool,
    pub(crate) auth: Arc<AuthState>,
    pub(crate) sessions: Arc<SessionSettings>,
    pub(crate) trusted_proxies: Arc<TrustedProxies>,
}

impl AppState {
    pub fn new(
        db: PgPool,
        registration: &RegistrationConfig,
        email_verification: &EmailVerificationConfig,
        sessions: &SessionConfig,
        trusted_proxies: TrustedProxies,
        mailer: Option<Mailer>,
    ) -> Self {
        Self {
            auth: Arc::new(AuthState::new(
                &db,
                registration,
                email_verification,
                sessions,
                mailer,
            )),
            sessions: Arc::new(SessionSettings::new(sessions)),
            db,
            trusted_proxies: Arc::new(trusted_proxies),
        }
    }
}
