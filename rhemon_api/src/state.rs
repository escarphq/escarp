// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;

use sqlx::PgPool;

use crate::{
    accounts::{AuthState, SessionSettings},
    articles::{ArticleState, SearchState},
    client_ip::TrustedProxies,
    config::{
        ArticleConfig, DraftConfig, EmailVerificationConfig, RegistrationConfig, SessionConfig,
    },
    document_reads::DocumentReads,
    drafts::DraftState,
    mail::Mailer,
    media::MediaState,
    request_bodies::RequestBodies,
};

#[derive(Clone)]
pub struct AppState {
    pub(crate) db: PgPool,
    pub(crate) auth: Arc<AuthState>,
    pub(crate) sessions: Arc<SessionSettings>,
    pub(crate) articles: Arc<ArticleState>,
    pub(crate) document_reads: Arc<DocumentReads>,
    pub(crate) drafts: Arc<DraftState>,
    pub(crate) request_bodies: Arc<RequestBodies>,
    pub(crate) trusted_proxies: Arc<TrustedProxies>,
    pub(crate) media: Option<Arc<MediaState>>,
    pub(crate) search: Arc<SearchState>,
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
            document_reads: Arc::new(DocumentReads::default()),
            drafts: Arc::new(DraftState::new(&DraftConfig::default())),
            request_bodies: Arc::new(RequestBodies::default()),
            db,
            trusted_proxies: Arc::new(trusted_proxies),
            media: None,
            search: Arc::new(SearchState::default()),
        }
    }

    pub fn with_document_reads(mut self, document_reads: Arc<DocumentReads>) -> Self {
        self.document_reads = document_reads;
        self
    }

    pub fn with_drafts(mut self, drafts: &DraftConfig) -> Self {
        self.drafts = Arc::new(DraftState::new(drafts));
        self
    }

    pub fn with_media(mut self, media: Arc<MediaState>) -> Self {
        self.media = Some(media);
        self
    }

    pub fn with_search(mut self, search: Arc<SearchState>) -> Self {
        self.search = search;
        self
    }
}
