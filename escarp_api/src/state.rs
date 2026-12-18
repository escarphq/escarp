// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;

use sqlx::PgPool;

use crate::{
    accounts::{AuthState, SessionSettings},
    articles::ArticleState,
    client_ip::TrustedProxies,
    config::{ArticleConfig, EmailVerificationConfig, RegistrationConfig, SessionConfig},
    mail::Mailer,
};

#[derive(Clone)]
pub struct AppState {
    pub(crate) db: PgPool,
    pub(crate) auth: Arc<AuthState>,
    pub(crate) sessions: Arc<SessionSettings>,
    pub(crate) articles: Arc<ArticleState>,
    pub(crate) trusted_proxies: Arc<TrustedProxies>,
}

impl AppState {
    pub fn new(
        db: PgPool,
        registration: &RegistrationConfig,
        email_verification: &EmailVerificationConfig,
        sessions: &SessionConfig,
        articles: &ArticleConfig,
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
            articles: Arc::new(ArticleState::new(articles)),
            db,
            trusted_proxies: Arc::new(trusted_proxies),
        }
    }
}
