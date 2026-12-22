// SPDX-License-Identifier: AGPL-3.0-only

use std::sync::Arc;

use sqlx::PgPool;

use crate::{
    account_export::AccountExports,
    accounts::{AllowedOrigin, AuthState, BotSettings, SessionSettings},
    articles::{ArticleState, SearchState},
    background_tasks::BackgroundTasks,
    client_ip::TrustedProxies,
    config::{
        ArticleConfig, BotConfig, DraftConfig, EmailVerificationConfig, RegistrationConfig,
        ReportConfig, SessionConfig,
    },
    document_reads::DocumentReads,
    drafts::DraftState,
    instance::{InvitationChecks, InvitationState},
    mail::Mailer,
    media::MediaState,
    redactions::{RedactionRegister, RegisterMismatch},
    reports::ReportState,
    request_bodies::RequestBodies,
};

#[derive(Clone)]
pub struct AppState {
    pub(crate) db: PgPool,
    pub(crate) auth: Arc<AuthState>,
    pub(crate) bots: Arc<BotSettings>,
    pub(crate) account_exports: Arc<AccountExports>,
    pub(crate) sessions: Arc<SessionSettings>,
    pub(crate) articles: Arc<ArticleState>,
    pub(crate) document_reads: Arc<DocumentReads>,
    pub(crate) drafts: Arc<DraftState>,
    pub(crate) invitation_checks: Arc<InvitationChecks>,
    pub(crate) invitations: Arc<InvitationState>,
    pub(crate) request_bodies: Arc<RequestBodies>,
    pub(crate) trusted_proxies: Arc<TrustedProxies>,
    pub(crate) media: Option<Arc<MediaState>>,
    pub(crate) search: Arc<SearchState>,
    pub(crate) reports: Arc<ReportState>,
    pub(crate) redaction_register: Option<Arc<RedactionRegister>>,
    pub(crate) register_mismatch: RegisterMismatch,
    pub(crate) background_tasks: BackgroundTasks,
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
        let background_tasks = BackgroundTasks::default();
        Self {
            auth: Arc::new(AuthState::new(
                &db,
                registration,
                email_verification,
                sessions,
                mailer,
                &background_tasks,
            )),
            bots: Arc::new(BotSettings::new(
                &BotConfig::default(),
                articles.document_write_concurrency,
            )),
            account_exports: Arc::new(AccountExports::default()),
            sessions: Arc::new(SessionSettings::new(sessions)),
            articles: Arc::new(ArticleState::new(articles)),
            document_reads: Arc::new(DocumentReads::default()),
            drafts: Arc::new(DraftState::new(&DraftConfig::default())),
            invitation_checks: Arc::new(InvitationChecks::default()),
            invitations: Arc::new(InvitationState::new(&email_verification.public_app_url)),
            request_bodies: Arc::new(RequestBodies::default()),
            db,
            trusted_proxies: Arc::new(trusted_proxies),
            media: None,
            search: Arc::new(SearchState::default()),
            redaction_register: None,
            register_mismatch: RegisterMismatch::default(),
            background_tasks,
            reports: Arc::new(ReportState::new(
                &ReportConfig::default(),
                AllowedOrigin::of_url(&email_verification.public_app_url),
            )),
        }
    }

    pub fn background_tasks(&self) -> &BackgroundTasks {
        &self.background_tasks
    }

    pub fn with_bots(mut self, bots: BotSettings) -> Self {
        self.bots = Arc::new(bots);
        self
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

    pub fn with_reports(mut self, reports: &ReportConfig) -> Self {
        self.reports = Arc::new(ReportState::new(reports, self.reports.origin()));
        self
    }

    pub fn with_redaction_register(mut self, register: Arc<RedactionRegister>) -> Self {
        self.redaction_register = Some(register);
        self
    }

    pub fn with_register_mismatch(mut self, mismatch: RegisterMismatch) -> Self {
        self.register_mismatch = mismatch;
        self
    }

    pub fn with_search(mut self, search: Arc<SearchState>) -> Self {
        self.search = search;
        self
    }
}
