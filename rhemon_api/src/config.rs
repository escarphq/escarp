// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    env,
    ffi::OsString,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    num::{NonZeroU64, NonZeroUsize},
    path::PathBuf,
    str::FromStr,
    thread,
    time::Duration,
};

use axum::http::Uri;
use url::{Host, Url};

use crate::{
    accounts::{EmailAddress, RecipientHashKey},
    client_ip::TrustedProxies,
    reports::ReportEncryptionKey,
};

const DEFAULT_BIND_ADDRESS: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 8080);
const DEFAULT_DATABASE_MAX_CONNECTIONS: u32 = 10;
const DEFAULT_DATABASE_ACQUIRE_TIMEOUT_SECONDS: u64 = 5;
const DEFAULT_REGISTRATION_RESERVATION_HOURS: u64 = 24;
const DEFAULT_REGISTRATION_RATE_LIMIT_REQUESTS: u32 = 10;
const DEFAULT_REGISTRATION_RATE_LIMIT_WINDOW_SECONDS: u64 = 3600;
const DEFAULT_PASSWORD_HASHING_QUEUE_LIMIT: usize = 32;
const DEFAULT_PASSWORD_HASHING_MAX_WAIT_SECONDS: u64 = 5;
const DEFAULT_PUBLIC_APP_URL: &str = "http://localhost:3000";
const DEFAULT_EMAIL_VERIFICATION_RECIPIENT_LIMIT: u32 = 5;
const DEFAULT_EMAIL_VERIFICATION_ACCOUNT_LIMIT: u32 = 3;
const DEFAULT_EMAIL_VERIFICATION_LIMIT_WINDOW_SECONDS: u64 = 3600;
const DEFAULT_EMAIL_VERIFICATION_RATE_LIMIT_REQUESTS: u32 = 10;
const DEFAULT_RESEND_QUEUE_CAPACITY: usize = 100;
const DEFAULT_REGISTRATION_CLEANUP_INTERVAL_SECONDS: u64 = 300;
const DEFAULT_SESSION_IDLE_TIMEOUT_SECONDS: u64 = 7 * 24 * SECONDS_PER_HOUR;
const DEFAULT_SESSION_LIFETIME_SECONDS: u64 = 30 * 24 * SECONDS_PER_HOUR;
const DEFAULT_SESSION_MAX_PER_USER: u32 = 100;
const DEFAULT_SESSION_CLEANUP_INTERVAL_SECONDS: u64 = 600;
const DEFAULT_LOGIN_RATE_LIMIT_REQUESTS: u32 = 20;
const DEFAULT_LOGIN_RATE_LIMIT_WINDOW_SECONDS: u64 = 300;
const DEFAULT_LOGIN_IDENTIFIER_LIMIT: u32 = 10;
const DEFAULT_LOGIN_IDENTIFIER_LIMIT_WINDOW_SECONDS: u64 = 900;
const DEFAULT_ARTICLE_CREATION_LIMIT: u32 = 20;
const DEFAULT_ARTICLE_PUBLISH_LIMIT: u32 = 120;
const DEFAULT_ARTICLE_LIMIT_WINDOW_SECONDS: u64 = SECONDS_PER_HOUR;
const DEFAULT_ARTICLE_SNAPSHOT_QUOTA_BYTES: u64 = 256 * 1024 * 1024;
const DEFAULT_ARTICLE_SNAPSHOT_QUOTA_WINDOW_SECONDS: u64 = 24 * SECONDS_PER_HOUR;
const DEFAULT_ARTICLE_DOCUMENT_WRITE_CONCURRENCY: usize = 2;
const DEFAULT_BOTS_PER_ACCOUNT: u32 = 5;
const DEFAULT_BOT_ARTICLE_CREATION_LIMIT: u32 = 10;
const DEFAULT_BOT_PUBLISH_LIMIT: u32 = 60;
const DEFAULT_BOT_SNAPSHOT_QUOTA_BYTES: u64 = 128 * 1024 * 1024;
const DEFAULT_BOT_ARTICLE_COOLDOWN_SECONDS: u64 = 10 * 60;
const DEFAULT_DOCUMENT_READ_MEMORY_BYTES: u64 = 512 * 1024 * 1024;
const MIN_DOCUMENT_READ_MEMORY_BYTES: u64 = 16 * 1024 * 1024;
const DEFAULT_DRAFT_LIMIT: u32 = 100;
const DEFAULT_DRAFT_QUOTA_BYTES: u64 = 50 * 1024 * 1024;
const DEFAULT_DRAFT_SAVE_LIMIT: u32 = 60;
const DEFAULT_DRAFT_SAVE_LIMIT_WINDOW_SECONDS: u64 = 60;
const DEFAULT_DRAFT_DOCUMENT_CONCURRENCY: usize = 2;
const DEFAULT_MEDIA_LOCAL_DIRECTORY: &str = "data/media";
const DEFAULT_MEDIA_S3_REGION: &str = "us-east-1";
const DEFAULT_MEDIA_MAX_UPLOAD_BYTES: u64 = 20 * 1024 * 1024;
const MAX_MEDIA_UPLOAD_BYTES: u64 = 256 * 1024 * 1024;
const DEFAULT_MEDIA_MAX_PIXELS: u64 = 40_000_000;
const DEFAULT_MEDIA_MAX_DIMENSION: u32 = 16_384;
const DEFAULT_MEDIA_QUOTA_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const DEFAULT_MEDIA_QUOTA_ITEMS: u32 = 5_000;
const DEFAULT_MEDIA_UPLOAD_CONCURRENCY: usize = 4;
const DEFAULT_MEDIA_ACCOUNT_UPLOAD_CONCURRENCY: u32 = 2;
const DEFAULT_MEDIA_PROCESSING_CONCURRENCY: usize = 1;
const DEFAULT_MEDIA_UPLOAD_TIMEOUT_SECONDS: u64 = 300;
const DEFAULT_MEDIA_CLEANUP_INTERVAL_SECONDS: u64 = 600;
const DEFAULT_REDACTION_REGISTER_S3_REGION: &str = "us-east-1";
const DEFAULT_REDACTION_REGISTER_RETENTION_DAYS: u64 = 30;
const MIN_REDACTION_REGISTER_RETENTION_DAYS: u64 = 30;
const AWS_ENDPOINT: &str = "aws";
const REDACTION_REGISTER_VARIABLE_PREFIX: &str = "RHEMON_REDACTION_REGISTER_";
const DEFAULT_MAIL_FILE_DIRECTORY: &str = "mail-outbox";
const DEFAULT_MAIL_FILE_SENDER: &str = "Rhemon <noreply@localhost>";
const VARIABLE_PREFIX: &str = "RHEMON_";
const FORMER_VARIABLE_PREFIX: &str = "ESCARP_";
const DATABASE_URL_VARIABLE: &str = "DATABASE_URL";
const VARIABLES_REJECTED_WHEN_BLANK: [&str; 3] = [
    "RHEMON_PUBLIC_APP_URL",
    "RHEMON_DATABASE_RUNTIME_ROLE",
    "RHEMON_OPENSEARCH_CA_CERTIFICATE_FILE",
];
const DEFAULT_OPENSEARCH_INDEX_PREFIX: &str = "rhemon";
const MAX_OPENSEARCH_INDEX_PREFIX_LENGTH: usize = 50;
const SECONDS_PER_HOUR: u64 = 3600;
const SECONDS_PER_DAY: u64 = 24 * SECONDS_PER_HOUR;
const MAX_DATABASE_ROLE_NAME_BYTES: usize = 63;

pub struct Config {
    pub bind_address: SocketAddr,
    pub log_format: LogFormat,
    pub trusted_proxies: TrustedProxies,
    pub database: DatabaseConfig,
    pub registration: RegistrationConfig,
    pub email_verification: EmailVerificationConfig,
    pub sessions: SessionConfig,
    pub articles: ArticleConfig,
    pub bots: BotConfig,
    pub document_reads: DocumentReadConfig,
    pub drafts: DraftConfig,
    pub media: MediaConfig,
    pub media_storage: MediaStorageConfig,
    pub redaction_register: Option<RedactionRegisterConfig>,
    pub search: SearchConfig,
    pub mail: MailConfig,
    pub reports: ReportConfig,
}

pub struct DatabaseConfig {
    pub url: String,
    pub max_connections: u32,
    pub acquire_timeout: Duration,
    pub run_migrations: bool,
    pub migration_url: Option<String>,
    pub runtime_role: Option<String>,
    pub local_development: bool,
}

impl DatabaseConfig {
    pub fn migration_url(&self) -> Result<&str, ConfigError> {
        self.migration_url
            .as_deref()
            .ok_or(ConfigError::RequiredOutsideLocalDevelopment(
                "RHEMON_MIGRATION_DATABASE_URL",
            ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrationConfig {
    pub reservation_period: Duration,
    pub rate_limit_requests: u32,
    pub rate_limit_window: Duration,
    pub password_hashing_concurrency: NonZeroUsize,
    pub password_hashing_queue_limit: usize,
    pub password_hashing_max_wait: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailVerificationConfig {
    pub public_app_url: String,
    pub recipient_limit: u32,
    pub account_limit: u32,
    pub limit_window: Duration,
    pub rate_limit_requests: u32,
    pub resend_queue_capacity: NonZeroUsize,
    pub cleanup_interval: Duration,
    pub recipient_hash_key: Option<RecipientHashKey>,
}

impl Default for EmailVerificationConfig {
    fn default() -> Self {
        Self {
            public_app_url: DEFAULT_PUBLIC_APP_URL.to_owned(),
            recipient_limit: DEFAULT_EMAIL_VERIFICATION_RECIPIENT_LIMIT,
            account_limit: DEFAULT_EMAIL_VERIFICATION_ACCOUNT_LIMIT,
            limit_window: Duration::from_secs(DEFAULT_EMAIL_VERIFICATION_LIMIT_WINDOW_SECONDS),
            rate_limit_requests: DEFAULT_EMAIL_VERIFICATION_RATE_LIMIT_REQUESTS,
            resend_queue_capacity: NonZeroUsize::new(DEFAULT_RESEND_QUEUE_CAPACITY)
                .unwrap_or(NonZeroUsize::MIN),
            cleanup_interval: Duration::from_secs(DEFAULT_REGISTRATION_CLEANUP_INTERVAL_SECONDS),
            recipient_hash_key: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionConfig {
    pub idle_timeout: Duration,
    pub lifetime: Duration,
    pub max_per_user: u32,
    pub cookie_secure: bool,
    pub cleanup_interval: Duration,
    pub login_rate_limit_requests: u32,
    pub login_rate_limit_window: Duration,
    pub login_identifier_limit: u32,
    pub login_identifier_limit_window: Duration,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            idle_timeout: Duration::from_secs(DEFAULT_SESSION_IDLE_TIMEOUT_SECONDS),
            lifetime: Duration::from_secs(DEFAULT_SESSION_LIFETIME_SECONDS),
            max_per_user: DEFAULT_SESSION_MAX_PER_USER,
            cookie_secure: true,
            cleanup_interval: Duration::from_secs(DEFAULT_SESSION_CLEANUP_INTERVAL_SECONDS),
            login_rate_limit_requests: DEFAULT_LOGIN_RATE_LIMIT_REQUESTS,
            login_rate_limit_window: Duration::from_secs(DEFAULT_LOGIN_RATE_LIMIT_WINDOW_SECONDS),
            login_identifier_limit: DEFAULT_LOGIN_IDENTIFIER_LIMIT,
            login_identifier_limit_window: Duration::from_secs(
                DEFAULT_LOGIN_IDENTIFIER_LIMIT_WINDOW_SECONDS,
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleConfig {
    pub creation_limit: u32,
    pub publish_limit: u32,
    pub limit_window: Duration,
    pub snapshot_quota_bytes: u64,
    pub snapshot_quota_window: Duration,
    pub document_write_concurrency: NonZeroUsize,
}

impl Default for ArticleConfig {
    fn default() -> Self {
        Self {
            creation_limit: DEFAULT_ARTICLE_CREATION_LIMIT,
            publish_limit: DEFAULT_ARTICLE_PUBLISH_LIMIT,
            limit_window: Duration::from_secs(DEFAULT_ARTICLE_LIMIT_WINDOW_SECONDS),
            snapshot_quota_bytes: DEFAULT_ARTICLE_SNAPSHOT_QUOTA_BYTES,
            snapshot_quota_window: Duration::from_secs(
                DEFAULT_ARTICLE_SNAPSHOT_QUOTA_WINDOW_SECONDS,
            ),
            document_write_concurrency: NonZeroUsize::new(
                DEFAULT_ARTICLE_DOCUMENT_WRITE_CONCURRENCY,
            )
            .unwrap_or(NonZeroUsize::MIN),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotConfig {
    pub bots_per_account: u32,
    pub article_creation_limit: u32,
    pub publish_limit: u32,
    pub snapshot_quota_bytes: u64,
    pub article_cooldown: Duration,
}

impl Default for BotConfig {
    fn default() -> Self {
        Self {
            bots_per_account: DEFAULT_BOTS_PER_ACCOUNT,
            article_creation_limit: DEFAULT_BOT_ARTICLE_CREATION_LIMIT,
            publish_limit: DEFAULT_BOT_PUBLISH_LIMIT,
            snapshot_quota_bytes: DEFAULT_BOT_SNAPSHOT_QUOTA_BYTES,
            article_cooldown: Duration::from_secs(DEFAULT_BOT_ARTICLE_COOLDOWN_SECONDS),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentReadConfig {
    pub memory_bytes: NonZeroU64,
}

impl Default for DocumentReadConfig {
    fn default() -> Self {
        Self {
            memory_bytes: NonZeroU64::new(DEFAULT_DOCUMENT_READ_MEMORY_BYTES)
                .unwrap_or(NonZeroU64::MIN),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftConfig {
    pub draft_limit: u32,
    pub quota_bytes: u64,
    pub save_limit: u32,
    pub save_limit_window: Duration,
    pub document_concurrency: NonZeroUsize,
}

impl Default for DraftConfig {
    fn default() -> Self {
        Self {
            draft_limit: DEFAULT_DRAFT_LIMIT,
            quota_bytes: DEFAULT_DRAFT_QUOTA_BYTES,
            save_limit: DEFAULT_DRAFT_SAVE_LIMIT,
            save_limit_window: Duration::from_secs(DEFAULT_DRAFT_SAVE_LIMIT_WINDOW_SECONDS),
            document_concurrency: NonZeroUsize::new(DEFAULT_DRAFT_DOCUMENT_CONCURRENCY)
                .unwrap_or(NonZeroUsize::MIN),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaConfig {
    pub max_upload_bytes: u64,
    pub max_pixels: u64,
    pub max_dimension: u32,
    pub quota_bytes: u64,
    pub quota_items: u32,
    pub upload_concurrency: NonZeroUsize,
    pub account_upload_concurrency: u32,
    pub processing_concurrency: NonZeroUsize,
    pub upload_timeout: Duration,
    pub cleanup_interval: Duration,
}

impl Default for MediaConfig {
    fn default() -> Self {
        Self {
            max_upload_bytes: DEFAULT_MEDIA_MAX_UPLOAD_BYTES,
            max_pixels: DEFAULT_MEDIA_MAX_PIXELS,
            max_dimension: DEFAULT_MEDIA_MAX_DIMENSION,
            quota_bytes: DEFAULT_MEDIA_QUOTA_BYTES,
            quota_items: DEFAULT_MEDIA_QUOTA_ITEMS,
            upload_concurrency: NonZeroUsize::new(DEFAULT_MEDIA_UPLOAD_CONCURRENCY)
                .unwrap_or(NonZeroUsize::MIN),
            account_upload_concurrency: DEFAULT_MEDIA_ACCOUNT_UPLOAD_CONCURRENCY,
            processing_concurrency: NonZeroUsize::new(DEFAULT_MEDIA_PROCESSING_CONCURRENCY)
                .unwrap_or(NonZeroUsize::MIN),
            upload_timeout: Duration::from_secs(DEFAULT_MEDIA_UPLOAD_TIMEOUT_SECONDS),
            cleanup_interval: Duration::from_secs(DEFAULT_MEDIA_CLEANUP_INTERVAL_SECONDS),
        }
    }
}

pub enum MediaStorageConfig {
    Local { directory: PathBuf },
    S3(S3StorageConfig),
}

pub struct S3StorageConfig {
    pub bucket: String,
    pub region: String,
    pub endpoint: Option<String>,
    pub access_key_id: String,
    pub secret_access_key: String,
    pub virtual_hosted_style: bool,
}

pub struct RedactionRegisterConfig {
    pub location: RedactionRegisterLocation,
    pub retention: Duration,
}

pub enum RedactionRegisterLocation {
    Local { directory: PathBuf },
    S3(RedactionRegisterS3Config),
}

pub struct RedactionRegisterS3Config {
    pub storage: S3StorageConfig,
    pub prefix: String,
}

pub enum SearchConfig {
    Disabled,
    OpenSearch(OpenSearchConfig),
}

pub struct OpenSearchConfig {
    pub url: Url,
    pub credentials: Option<OpenSearchCredentials>,
    pub ca_certificate: Option<PathBuf>,
    pub index_prefix: String,
}

pub struct OpenSearchCredentials {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReportConfig {
    pub email: Option<EmailAddress>,
    pub url: Option<Url>,
    pub encryption_key: Option<ReportEncryptionKey>,
}

pub struct MailConfig {
    pub transport: MailTransportConfig,
    pub sender: Option<String>,
    pub reply_to: Option<String>,
}

pub enum MailTransportConfig {
    Disabled,
    File { directory: PathBuf },
    Smtp { url: String },
}

impl Default for RegistrationConfig {
    fn default() -> Self {
        Self {
            reservation_period: Duration::from_secs(
                DEFAULT_REGISTRATION_RESERVATION_HOURS * SECONDS_PER_HOUR,
            ),
            rate_limit_requests: DEFAULT_REGISTRATION_RATE_LIMIT_REQUESTS,
            rate_limit_window: Duration::from_secs(DEFAULT_REGISTRATION_RATE_LIMIT_WINDOW_SECONDS),
            password_hashing_concurrency: thread::available_parallelism()
                .unwrap_or(NonZeroUsize::MIN),
            password_hashing_queue_limit: DEFAULT_PASSWORD_HASHING_QUEUE_LIMIT,
            password_hashing_max_wait: Duration::from_secs(
                DEFAULT_PASSWORD_HASHING_MAX_WAIT_SECONDS,
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFormat {
    Text,
    Json,
}

impl FromStr for LogFormat {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "text" => Ok(Self::Text),
            "json" => Ok(Self::Json),
            other => Err(format!("expected `text` or `json`, got `{other}`")),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("missing required environment variable {0}")]
    MissingValue(&'static str),
    #[error("invalid value for {name}: {reason}")]
    InvalidValue { name: &'static str, reason: String },
    #[error(
        "environment variables now start with {VARIABLE_PREFIX} instead of \
         {FORMER_VARIABLE_PREFIX}; rename {}",
        .0.join(", ")
    )]
    RenamedVariables(Vec<String>),
    #[error("the value of the environment variable {0} is not valid UTF-8")]
    UndecodableValue(String),
    #[error(
        "{0} must be set unless RHEMON_PUBLIC_APP_URL is an http URL on localhost or a \
         loopback, private or link-local address"
    )]
    RequiredOutsideLocalDevelopment(&'static str),
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        reject_renamed_variables(env::vars_os().map(|(name, _)| name))?;
        reject_undecodable_values(env::vars_os())?;
        Self::from_lookup(|name| env::var(name).ok())
    }

    fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let lookup = |name: &str| {
            lookup(name).filter(|value| {
                !value.trim().is_empty() || VARIABLES_REJECTED_WHEN_BLANK.contains(&name)
            })
        };
        let email_verification = EmailVerificationConfig::from_lookup(&lookup)?;
        let local_development = is_local_development_url(&email_verification.public_app_url);
        let config = Self {
            bind_address: parse_or_default(
                &lookup,
                "RHEMON_API_BIND_ADDRESS",
                DEFAULT_BIND_ADDRESS,
            )?,
            log_format: parse_or_default(&lookup, "RHEMON_LOG_FORMAT", LogFormat::Text)?,
            trusted_proxies: parse_or_default(
                &lookup,
                "RHEMON_TRUSTED_PROXIES",
                TrustedProxies::default(),
            )?,
            database: DatabaseConfig::from_lookup(&lookup, local_development)?,
            registration: RegistrationConfig::from_lookup(&lookup)?,
            email_verification,
            sessions: SessionConfig::from_lookup(&lookup)?,
            articles: ArticleConfig::from_lookup(&lookup)?,
            bots: BotConfig::from_lookup(&lookup)?,
            document_reads: DocumentReadConfig::from_lookup(&lookup)?,
            drafts: DraftConfig::from_lookup(&lookup)?,
            media: MediaConfig::from_lookup(&lookup)?,
            media_storage: MediaStorageConfig::from_lookup(&lookup)?,
            redaction_register: RedactionRegisterConfig::from_lookup(&lookup)?,
            search: SearchConfig::from_lookup(&lookup)?,
            mail: MailConfig::from_lookup(&lookup)?,
            reports: ReportConfig::from_lookup(&lookup)?,
        };
        let mail_enabled = !matches!(config.mail.transport, MailTransportConfig::Disabled);
        if mail_enabled && config.email_verification.recipient_hash_key.is_none() {
            return Err(ConfigError::MissingValue(
                "RHEMON_EMAIL_VERIFICATION_HASH_KEY",
            ));
        }
        if !config.sessions.cookie_secure
            && !is_local_development_url(&config.email_verification.public_app_url)
        {
            return Err(ConfigError::InvalidValue {
                name: "RHEMON_SESSION_COOKIE_SECURE",
                reason: "may only be false when RHEMON_PUBLIC_APP_URL is an http URL on \
                         localhost or a loopback, private or link-local address"
                    .to_owned(),
            });
        }
        config
            .reports
            .require_complete_for(&config.email_verification.public_app_url)?;
        match &config.redaction_register {
            Some(register) => register
                .location
                .require_distinct_from(&config.media_storage)?,
            None if !local_development => {
                return Err(ConfigError::RequiredOutsideLocalDevelopment(
                    "RHEMON_REDACTION_REGISTER_STORAGE",
                ));
            }
            None => {}
        }
        Ok(config)
    }
}

fn reject_renamed_variables(names: impl Iterator<Item = OsString>) -> Result<(), ConfigError> {
    let mut renamed: Vec<String> = names
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| name.starts_with(FORMER_VARIABLE_PREFIX))
        .collect();
    if renamed.is_empty() {
        return Ok(());
    }
    renamed.sort_unstable();
    Err(ConfigError::RenamedVariables(renamed))
}

fn reject_undecodable_values(
    variables: impl Iterator<Item = (OsString, OsString)>,
) -> Result<(), ConfigError> {
    for (name, value) in variables {
        let name = name.to_string_lossy();
        let is_setting = name.starts_with(VARIABLE_PREFIX) || name == DATABASE_URL_VARIABLE;
        if is_setting && value.to_str().is_none() {
            return Err(ConfigError::UndecodableValue(name.into_owned()));
        }
    }
    Ok(())
}

fn is_local_development_url(url: &str) -> bool {
    let Ok(uri) = url.parse::<Uri>() else {
        return false;
    };
    let Some(host) = uri.host().filter(|_| uri.scheme_str() == Some("http")) else {
        return false;
    };
    let host = host.to_ascii_lowercase();
    if host == "localhost" || host.ends_with(".localhost") {
        return true;
    }
    match host.trim_start_matches('[').trim_end_matches(']').parse() {
        Ok(IpAddr::V4(address)) => {
            address.is_loopback() || address.is_private() || address.is_link_local()
        }
        Ok(IpAddr::V6(address)) => {
            address.is_loopback() || address.is_unique_local() || address.is_unicast_link_local()
        }
        Err(_) => false,
    }
}

impl EmailVerificationConfig {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let defaults = Self::default();
        let public_app_url = match lookup("RHEMON_PUBLIC_APP_URL") {
            Some(url) => parse_public_app_url(&url)?,
            None => defaults.public_app_url,
        };
        let recipient_limit = parse_or_default(
            lookup,
            "RHEMON_EMAIL_VERIFICATION_RECIPIENT_LIMIT",
            defaults.recipient_limit,
        )?;
        let account_limit = parse_or_default(
            lookup,
            "RHEMON_EMAIL_VERIFICATION_ACCOUNT_LIMIT",
            defaults.account_limit,
        )?;
        let limit_window_seconds = parse_or_default(
            lookup,
            "RHEMON_EMAIL_VERIFICATION_LIMIT_WINDOW_SECONDS",
            DEFAULT_EMAIL_VERIFICATION_LIMIT_WINDOW_SECONDS,
        )?;
        let rate_limit_requests = parse_or_default(
            lookup,
            "RHEMON_EMAIL_VERIFICATION_RATE_LIMIT_REQUESTS",
            defaults.rate_limit_requests,
        )?;
        let resend_queue_capacity = parse_or_default(
            lookup,
            "RHEMON_EMAIL_VERIFICATION_RESEND_QUEUE_CAPACITY",
            defaults.resend_queue_capacity,
        )?;
        let cleanup_interval_seconds = parse_or_default(
            lookup,
            "RHEMON_REGISTRATION_CLEANUP_INTERVAL_SECONDS",
            DEFAULT_REGISTRATION_CLEANUP_INTERVAL_SECONDS,
        )?;

        let recipient_hash_key = lookup("RHEMON_EMAIL_VERIFICATION_HASH_KEY")
            .map(|key| {
                RecipientHashKey::from_hex(key.trim()).map_err(|error| ConfigError::InvalidValue {
                    name: "RHEMON_EMAIL_VERIFICATION_HASH_KEY",
                    reason: error.to_string(),
                })
            })
            .transpose()?;

        require_positive(
            "RHEMON_EMAIL_VERIFICATION_RECIPIENT_LIMIT",
            recipient_limit.into(),
        )?;
        require_positive(
            "RHEMON_EMAIL_VERIFICATION_ACCOUNT_LIMIT",
            account_limit.into(),
        )?;
        require_positive(
            "RHEMON_EMAIL_VERIFICATION_LIMIT_WINDOW_SECONDS",
            limit_window_seconds,
        )?;
        require_positive(
            "RHEMON_EMAIL_VERIFICATION_RATE_LIMIT_REQUESTS",
            rate_limit_requests.into(),
        )?;
        require_positive(
            "RHEMON_REGISTRATION_CLEANUP_INTERVAL_SECONDS",
            cleanup_interval_seconds,
        )?;

        Ok(Self {
            public_app_url,
            recipient_limit,
            account_limit,
            limit_window: Duration::from_secs(limit_window_seconds),
            rate_limit_requests,
            resend_queue_capacity,
            cleanup_interval: Duration::from_secs(cleanup_interval_seconds),
            recipient_hash_key,
        })
    }
}

fn parse_public_app_url(value: &str) -> Result<String, ConfigError> {
    let invalid = |reason: &str| ConfigError::InvalidValue {
        name: "RHEMON_PUBLIC_APP_URL",
        reason: reason.to_owned(),
    };
    let uri: Uri = value
        .parse()
        .map_err(|_| invalid("must be an absolute http or https URL"))?;
    if !matches!(uri.scheme_str(), Some("http" | "https")) || uri.authority().is_none() {
        return Err(invalid("must be an absolute http or https URL"));
    }
    if uri.query().is_some() || value.contains('#') {
        return Err(invalid("must not contain a query or fragment"));
    }
    Ok(value.trim_end_matches('/').to_owned())
}

impl ReportConfig {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let email = lookup("RHEMON_REPORT_EMAIL")
            .map(|value| {
                EmailAddress::parse(&value).map_err(|error| ConfigError::InvalidValue {
                    name: "RHEMON_REPORT_EMAIL",
                    reason: error.to_string(),
                })
            })
            .transpose()?;
        let url = lookup("RHEMON_REPORT_URL")
            .map(|value| parse_report_url(value.trim()))
            .transpose()?;
        let encryption_key = lookup("RHEMON_REPORT_ENCRYPTION_KEY")
            .map(|value| {
                ReportEncryptionKey::from_hex(value.trim()).map_err(|error| {
                    ConfigError::InvalidValue {
                        name: "RHEMON_REPORT_ENCRYPTION_KEY",
                        reason: error.to_string(),
                    }
                })
            })
            .transpose()?;
        Ok(Self {
            email,
            url,
            encryption_key,
        })
    }

    fn require_complete_for(&self, public_app_url: &str) -> Result<(), ConfigError> {
        let local_development = is_local_development_url(public_app_url);
        if local_development {
            return Ok(());
        }
        if self.url.as_ref().is_some_and(|url| url.scheme() == "http") {
            return Err(ConfigError::InvalidValue {
                name: "RHEMON_REPORT_URL",
                reason: "must be an https URL unless RHEMON_PUBLIC_APP_URL is an http URL on \
                         localhost or a loopback, private or link-local address"
                    .to_owned(),
            });
        }
        if self.email.is_none() && self.url.is_none() {
            return Err(ConfigError::RequiredOutsideLocalDevelopment(
                "RHEMON_REPORT_EMAIL or RHEMON_REPORT_URL",
            ));
        }
        if self.encryption_key.is_none() {
            return Err(ConfigError::RequiredOutsideLocalDevelopment(
                "RHEMON_REPORT_ENCRYPTION_KEY",
            ));
        }
        Ok(())
    }
}

fn parse_report_url(value: &str) -> Result<Url, ConfigError> {
    let invalid = |reason: &str| ConfigError::InvalidValue {
        name: "RHEMON_REPORT_URL",
        reason: reason.to_owned(),
    };
    let url = Url::parse(value).map_err(|_| invalid("must be an absolute https URL"))?;
    if !matches!(url.scheme(), "http" | "https") || !url.has_host() {
        return Err(invalid("must be an absolute https URL"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(invalid("must not contain credentials"));
    }
    if url.fragment().is_some() {
        return Err(invalid("must not contain a fragment"));
    }
    Ok(url)
}

impl MailConfig {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let transport = match lookup("RHEMON_MAIL_TRANSPORT").as_deref() {
            None | Some("none") => MailTransportConfig::Disabled,
            Some("file") => MailTransportConfig::File {
                directory: lookup("RHEMON_MAIL_FILE_DIRECTORY")
                    .unwrap_or_else(|| DEFAULT_MAIL_FILE_DIRECTORY.to_owned())
                    .into(),
            },
            Some("smtp") => MailTransportConfig::Smtp {
                url: lookup("RHEMON_SMTP_URL")
                    .ok_or(ConfigError::MissingValue("RHEMON_SMTP_URL"))?,
            },
            Some(other) => {
                return Err(ConfigError::InvalidValue {
                    name: "RHEMON_MAIL_TRANSPORT",
                    reason: format!("expected `none`, `file` or `smtp`, got `{other}`"),
                });
            }
        };
        let sender = match (lookup("RHEMON_MAIL_FROM"), &transport) {
            (Some(sender), _) => Some(sender),
            (None, MailTransportConfig::Disabled) => None,
            (None, MailTransportConfig::File { .. }) => Some(DEFAULT_MAIL_FILE_SENDER.to_owned()),
            (None, MailTransportConfig::Smtp { .. }) => {
                return Err(ConfigError::MissingValue("RHEMON_MAIL_FROM"));
            }
        };
        Ok(Self {
            transport,
            sender,
            reply_to: lookup("RHEMON_MAIL_REPLY_TO"),
        })
    }
}

impl RegistrationConfig {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let defaults = Self::default();
        let reservation_hours = parse_or_default(
            lookup,
            "RHEMON_REGISTRATION_RESERVATION_HOURS",
            DEFAULT_REGISTRATION_RESERVATION_HOURS,
        )?;
        let rate_limit_requests = parse_or_default(
            lookup,
            "RHEMON_REGISTRATION_RATE_LIMIT_REQUESTS",
            defaults.rate_limit_requests,
        )?;
        let rate_limit_window_seconds = parse_or_default(
            lookup,
            "RHEMON_REGISTRATION_RATE_LIMIT_WINDOW_SECONDS",
            DEFAULT_REGISTRATION_RATE_LIMIT_WINDOW_SECONDS,
        )?;
        let password_hashing_concurrency = parse_or_default(
            lookup,
            "RHEMON_PASSWORD_HASHING_CONCURRENCY",
            defaults.password_hashing_concurrency,
        )?;
        let password_hashing_queue_limit = parse_or_default(
            lookup,
            "RHEMON_PASSWORD_HASHING_QUEUE_LIMIT",
            defaults.password_hashing_queue_limit,
        )?;
        let password_hashing_max_wait_seconds = parse_or_default(
            lookup,
            "RHEMON_PASSWORD_HASHING_MAX_WAIT_SECONDS",
            DEFAULT_PASSWORD_HASHING_MAX_WAIT_SECONDS,
        )?;

        require_positive("RHEMON_REGISTRATION_RESERVATION_HOURS", reservation_hours)?;
        require_positive(
            "RHEMON_REGISTRATION_RATE_LIMIT_REQUESTS",
            rate_limit_requests.into(),
        )?;
        require_positive(
            "RHEMON_REGISTRATION_RATE_LIMIT_WINDOW_SECONDS",
            rate_limit_window_seconds,
        )?;
        require_positive(
            "RHEMON_PASSWORD_HASHING_MAX_WAIT_SECONDS",
            password_hashing_max_wait_seconds,
        )?;
        let reservation_seconds =
            reservation_hours
                .checked_mul(SECONDS_PER_HOUR)
                .ok_or_else(|| ConfigError::InvalidValue {
                    name: "RHEMON_REGISTRATION_RESERVATION_HOURS",
                    reason: "is too large".to_owned(),
                })?;

        Ok(Self {
            reservation_period: Duration::from_secs(reservation_seconds),
            rate_limit_requests,
            rate_limit_window: Duration::from_secs(rate_limit_window_seconds),
            password_hashing_concurrency,
            password_hashing_queue_limit,
            password_hashing_max_wait: Duration::from_secs(password_hashing_max_wait_seconds),
        })
    }
}

impl SessionConfig {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let defaults = Self::default();
        let idle_timeout_seconds = parse_or_default(
            lookup,
            "RHEMON_SESSION_IDLE_TIMEOUT_SECONDS",
            DEFAULT_SESSION_IDLE_TIMEOUT_SECONDS,
        )?;
        let lifetime_seconds = parse_or_default(
            lookup,
            "RHEMON_SESSION_LIFETIME_SECONDS",
            DEFAULT_SESSION_LIFETIME_SECONDS,
        )?;
        let max_per_user =
            parse_or_default(lookup, "RHEMON_SESSION_MAX_PER_USER", defaults.max_per_user)?;
        let cookie_secure = parse_or_default(
            lookup,
            "RHEMON_SESSION_COOKIE_SECURE",
            defaults.cookie_secure,
        )?;
        let cleanup_interval_seconds = parse_or_default(
            lookup,
            "RHEMON_SESSION_CLEANUP_INTERVAL_SECONDS",
            DEFAULT_SESSION_CLEANUP_INTERVAL_SECONDS,
        )?;
        let login_rate_limit_requests = parse_or_default(
            lookup,
            "RHEMON_LOGIN_RATE_LIMIT_REQUESTS",
            defaults.login_rate_limit_requests,
        )?;
        let login_rate_limit_window_seconds = parse_or_default(
            lookup,
            "RHEMON_LOGIN_RATE_LIMIT_WINDOW_SECONDS",
            DEFAULT_LOGIN_RATE_LIMIT_WINDOW_SECONDS,
        )?;
        let login_identifier_limit = parse_or_default(
            lookup,
            "RHEMON_LOGIN_IDENTIFIER_LIMIT",
            defaults.login_identifier_limit,
        )?;
        let login_identifier_limit_window_seconds = parse_or_default(
            lookup,
            "RHEMON_LOGIN_IDENTIFIER_LIMIT_WINDOW_SECONDS",
            DEFAULT_LOGIN_IDENTIFIER_LIMIT_WINDOW_SECONDS,
        )?;

        require_positive("RHEMON_SESSION_IDLE_TIMEOUT_SECONDS", idle_timeout_seconds)?;
        require_positive("RHEMON_SESSION_LIFETIME_SECONDS", lifetime_seconds)?;
        require_positive("RHEMON_SESSION_MAX_PER_USER", max_per_user.into())?;
        require_positive(
            "RHEMON_SESSION_CLEANUP_INTERVAL_SECONDS",
            cleanup_interval_seconds,
        )?;
        require_positive(
            "RHEMON_LOGIN_RATE_LIMIT_REQUESTS",
            login_rate_limit_requests.into(),
        )?;
        require_positive(
            "RHEMON_LOGIN_RATE_LIMIT_WINDOW_SECONDS",
            login_rate_limit_window_seconds,
        )?;
        require_positive(
            "RHEMON_LOGIN_IDENTIFIER_LIMIT",
            login_identifier_limit.into(),
        )?;
        require_positive(
            "RHEMON_LOGIN_IDENTIFIER_LIMIT_WINDOW_SECONDS",
            login_identifier_limit_window_seconds,
        )?;
        if idle_timeout_seconds > lifetime_seconds {
            return Err(ConfigError::InvalidValue {
                name: "RHEMON_SESSION_IDLE_TIMEOUT_SECONDS",
                reason: "must not exceed RHEMON_SESSION_LIFETIME_SECONDS".to_owned(),
            });
        }

        Ok(Self {
            idle_timeout: Duration::from_secs(idle_timeout_seconds),
            lifetime: Duration::from_secs(lifetime_seconds),
            max_per_user,
            cookie_secure,
            cleanup_interval: Duration::from_secs(cleanup_interval_seconds),
            login_rate_limit_requests,
            login_rate_limit_window: Duration::from_secs(login_rate_limit_window_seconds),
            login_identifier_limit,
            login_identifier_limit_window: Duration::from_secs(
                login_identifier_limit_window_seconds,
            ),
        })
    }
}

impl ArticleConfig {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let defaults = Self::default();
        let creation_limit = parse_or_default(
            lookup,
            "RHEMON_ARTICLE_CREATION_LIMIT",
            defaults.creation_limit,
        )?;
        let publish_limit = parse_or_default(
            lookup,
            "RHEMON_ARTICLE_PUBLISH_LIMIT",
            defaults.publish_limit,
        )?;
        let limit_window_seconds = parse_or_default(
            lookup,
            "RHEMON_ARTICLE_LIMIT_WINDOW_SECONDS",
            DEFAULT_ARTICLE_LIMIT_WINDOW_SECONDS,
        )?;
        let snapshot_quota_bytes = parse_or_default(
            lookup,
            "RHEMON_ARTICLE_SNAPSHOT_QUOTA_BYTES",
            defaults.snapshot_quota_bytes,
        )?;
        let snapshot_quota_window_seconds = parse_or_default(
            lookup,
            "RHEMON_ARTICLE_SNAPSHOT_QUOTA_WINDOW_SECONDS",
            DEFAULT_ARTICLE_SNAPSHOT_QUOTA_WINDOW_SECONDS,
        )?;
        let document_write_concurrency = parse_or_default(
            lookup,
            "RHEMON_ARTICLE_DOCUMENT_WRITE_CONCURRENCY",
            defaults.document_write_concurrency,
        )?;

        require_positive("RHEMON_ARTICLE_CREATION_LIMIT", creation_limit.into())?;
        require_positive("RHEMON_ARTICLE_PUBLISH_LIMIT", publish_limit.into())?;
        require_positive("RHEMON_ARTICLE_LIMIT_WINDOW_SECONDS", limit_window_seconds)?;
        require_positive("RHEMON_ARTICLE_SNAPSHOT_QUOTA_BYTES", snapshot_quota_bytes)?;
        require_positive(
            "RHEMON_ARTICLE_SNAPSHOT_QUOTA_WINDOW_SECONDS",
            snapshot_quota_window_seconds,
        )?;

        Ok(Self {
            creation_limit,
            publish_limit,
            limit_window: Duration::from_secs(limit_window_seconds),
            snapshot_quota_bytes,
            snapshot_quota_window: Duration::from_secs(snapshot_quota_window_seconds),
            document_write_concurrency,
        })
    }
}

impl BotConfig {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let defaults = Self::default();
        let bots_per_account = parse_or_default(
            lookup,
            "RHEMON_BOT_LIMIT_PER_ACCOUNT",
            defaults.bots_per_account,
        )?;
        let article_creation_limit = parse_or_default(
            lookup,
            "RHEMON_BOT_ARTICLE_CREATION_LIMIT",
            defaults.article_creation_limit,
        )?;
        let publish_limit =
            parse_or_default(lookup, "RHEMON_BOT_PUBLISH_LIMIT", defaults.publish_limit)?;
        let snapshot_quota_bytes = parse_or_default(
            lookup,
            "RHEMON_BOT_SNAPSHOT_QUOTA_BYTES",
            defaults.snapshot_quota_bytes,
        )?;
        let article_cooldown_seconds = parse_or_default(
            lookup,
            "RHEMON_BOT_ARTICLE_COOLDOWN_SECONDS",
            DEFAULT_BOT_ARTICLE_COOLDOWN_SECONDS,
        )?;

        require_positive("RHEMON_BOT_LIMIT_PER_ACCOUNT", bots_per_account.into())?;
        require_positive(
            "RHEMON_BOT_ARTICLE_CREATION_LIMIT",
            article_creation_limit.into(),
        )?;
        require_positive("RHEMON_BOT_PUBLISH_LIMIT", publish_limit.into())?;
        require_positive("RHEMON_BOT_SNAPSHOT_QUOTA_BYTES", snapshot_quota_bytes)?;

        Ok(Self {
            bots_per_account,
            article_creation_limit,
            publish_limit,
            snapshot_quota_bytes,
            article_cooldown: Duration::from_secs(article_cooldown_seconds),
        })
    }
}

impl DocumentReadConfig {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let defaults = Self::default();
        let memory_bytes: NonZeroU64 = parse_or_default(
            lookup,
            "RHEMON_DOCUMENT_READ_MEMORY_BYTES",
            defaults.memory_bytes,
        )?;
        if memory_bytes.get() < MIN_DOCUMENT_READ_MEMORY_BYTES {
            return Err(ConfigError::InvalidValue {
                name: "RHEMON_DOCUMENT_READ_MEMORY_BYTES",
                reason: format!("must be at least {MIN_DOCUMENT_READ_MEMORY_BYTES}"),
            });
        }
        Ok(Self { memory_bytes })
    }
}

impl DraftConfig {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let defaults = Self::default();
        let draft_limit = parse_or_default(lookup, "RHEMON_DRAFT_LIMIT", defaults.draft_limit)?;
        let quota_bytes =
            parse_or_default(lookup, "RHEMON_DRAFT_QUOTA_BYTES", defaults.quota_bytes)?;
        let save_limit = parse_or_default(lookup, "RHEMON_DRAFT_SAVE_LIMIT", defaults.save_limit)?;
        let save_limit_window_seconds = parse_or_default(
            lookup,
            "RHEMON_DRAFT_SAVE_LIMIT_WINDOW_SECONDS",
            DEFAULT_DRAFT_SAVE_LIMIT_WINDOW_SECONDS,
        )?;
        let document_concurrency = parse_or_default(
            lookup,
            "RHEMON_DRAFT_DOCUMENT_CONCURRENCY",
            defaults.document_concurrency,
        )?;

        require_positive("RHEMON_DRAFT_LIMIT", draft_limit.into())?;
        require_positive("RHEMON_DRAFT_QUOTA_BYTES", quota_bytes)?;
        require_positive("RHEMON_DRAFT_SAVE_LIMIT", save_limit.into())?;
        require_positive(
            "RHEMON_DRAFT_SAVE_LIMIT_WINDOW_SECONDS",
            save_limit_window_seconds,
        )?;

        Ok(Self {
            draft_limit,
            quota_bytes,
            save_limit,
            save_limit_window: Duration::from_secs(save_limit_window_seconds),
            document_concurrency,
        })
    }
}

impl MediaConfig {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let defaults = Self::default();
        let max_upload_bytes = parse_or_default(
            lookup,
            "RHEMON_MEDIA_MAX_UPLOAD_BYTES",
            defaults.max_upload_bytes,
        )?;
        let max_pixels = parse_or_default(lookup, "RHEMON_MEDIA_MAX_PIXELS", defaults.max_pixels)?;
        let max_dimension =
            parse_or_default(lookup, "RHEMON_MEDIA_MAX_DIMENSION", defaults.max_dimension)?;
        let quota_bytes =
            parse_or_default(lookup, "RHEMON_MEDIA_QUOTA_BYTES", defaults.quota_bytes)?;
        let quota_items =
            parse_or_default(lookup, "RHEMON_MEDIA_QUOTA_ITEMS", defaults.quota_items)?;
        let upload_concurrency = parse_or_default(
            lookup,
            "RHEMON_MEDIA_UPLOAD_CONCURRENCY",
            defaults.upload_concurrency,
        )?;
        let account_upload_concurrency = parse_or_default(
            lookup,
            "RHEMON_MEDIA_ACCOUNT_UPLOAD_CONCURRENCY",
            defaults.account_upload_concurrency,
        )?;
        let processing_concurrency = parse_or_default(
            lookup,
            "RHEMON_MEDIA_PROCESSING_CONCURRENCY",
            defaults.processing_concurrency,
        )?;
        let upload_timeout_seconds = parse_or_default(
            lookup,
            "RHEMON_MEDIA_UPLOAD_TIMEOUT_SECONDS",
            DEFAULT_MEDIA_UPLOAD_TIMEOUT_SECONDS,
        )?;
        let cleanup_interval_seconds = parse_or_default(
            lookup,
            "RHEMON_MEDIA_CLEANUP_INTERVAL_SECONDS",
            DEFAULT_MEDIA_CLEANUP_INTERVAL_SECONDS,
        )?;

        require_positive("RHEMON_MEDIA_MAX_UPLOAD_BYTES", max_upload_bytes)?;
        if max_upload_bytes > MAX_MEDIA_UPLOAD_BYTES {
            return Err(ConfigError::InvalidValue {
                name: "RHEMON_MEDIA_MAX_UPLOAD_BYTES",
                reason: format!("must not exceed {MAX_MEDIA_UPLOAD_BYTES}"),
            });
        }
        require_positive("RHEMON_MEDIA_MAX_PIXELS", max_pixels)?;
        require_positive("RHEMON_MEDIA_MAX_DIMENSION", max_dimension.into())?;
        require_positive("RHEMON_MEDIA_QUOTA_BYTES", quota_bytes)?;
        require_positive("RHEMON_MEDIA_QUOTA_ITEMS", quota_items.into())?;
        require_positive(
            "RHEMON_MEDIA_ACCOUNT_UPLOAD_CONCURRENCY",
            account_upload_concurrency.into(),
        )?;
        require_positive(
            "RHEMON_MEDIA_UPLOAD_TIMEOUT_SECONDS",
            upload_timeout_seconds,
        )?;
        require_positive(
            "RHEMON_MEDIA_CLEANUP_INTERVAL_SECONDS",
            cleanup_interval_seconds,
        )?;

        Ok(Self {
            max_upload_bytes,
            max_pixels,
            max_dimension,
            quota_bytes,
            quota_items,
            upload_concurrency,
            account_upload_concurrency,
            processing_concurrency,
            upload_timeout: Duration::from_secs(upload_timeout_seconds),
            cleanup_interval: Duration::from_secs(cleanup_interval_seconds),
        })
    }
}

impl MediaStorageConfig {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        match lookup("RHEMON_MEDIA_STORAGE").as_deref() {
            None | Some("local") => Ok(Self::Local {
                directory: lookup("RHEMON_MEDIA_LOCAL_DIRECTORY")
                    .unwrap_or_else(|| DEFAULT_MEDIA_LOCAL_DIRECTORY.to_owned())
                    .into(),
            }),
            Some("s3") => S3StorageConfig::from_lookup(lookup).map(Self::S3),
            Some(other) => Err(ConfigError::InvalidValue {
                name: "RHEMON_MEDIA_STORAGE",
                reason: format!("expected `local` or `s3`, got `{other}`"),
            }),
        }
    }
}

impl S3StorageConfig {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let required = |name: &'static str| lookup(name).ok_or(ConfigError::MissingValue(name));
        let endpoint = lookup("RHEMON_MEDIA_S3_ENDPOINT");
        if let Some(endpoint) = &endpoint {
            require_http_endpoint("RHEMON_MEDIA_S3_ENDPOINT", endpoint)?;
        }
        Ok(Self {
            bucket: required("RHEMON_MEDIA_S3_BUCKET")?,
            region: lookup("RHEMON_MEDIA_S3_REGION")
                .unwrap_or_else(|| DEFAULT_MEDIA_S3_REGION.to_owned()),
            endpoint,
            access_key_id: required("RHEMON_MEDIA_S3_ACCESS_KEY_ID")?,
            secret_access_key: required("RHEMON_MEDIA_S3_SECRET_ACCESS_KEY")?,
            virtual_hosted_style: parse_or_default(
                lookup,
                "RHEMON_MEDIA_S3_VIRTUAL_HOSTED_STYLE",
                false,
            )?,
        })
    }
}

fn require_http_endpoint(name: &'static str, endpoint: &str) -> Result<(), ConfigError> {
    let scheme = endpoint
        .parse::<Uri>()
        .ok()
        .and_then(|uri| uri.scheme_str().map(str::to_owned));
    if matches!(scheme.as_deref(), Some("http" | "https")) {
        return Ok(());
    }
    Err(ConfigError::InvalidValue {
        name,
        reason: "must be an http or https URL".to_owned(),
    })
}

impl RedactionRegisterConfig {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Option<Self>, ConfigError> {
        let retention_days = parse_or_default(
            lookup,
            "RHEMON_REDACTION_REGISTER_RETENTION_DAYS",
            DEFAULT_REDACTION_REGISTER_RETENTION_DAYS,
        )?;
        if retention_days < MIN_REDACTION_REGISTER_RETENTION_DAYS {
            return Err(ConfigError::InvalidValue {
                name: "RHEMON_REDACTION_REGISTER_RETENTION_DAYS",
                reason: format!(
                    "must be at least {MIN_REDACTION_REGISTER_RETENTION_DAYS}, the longest \
                     backup retention planned for rhemon.org"
                ),
            });
        }
        let location = match lookup("RHEMON_REDACTION_REGISTER_STORAGE").as_deref() {
            None => {
                reject_unused_register_variables(lookup)?;
                return Ok(None);
            }
            Some("local") => RedactionRegisterLocation::Local {
                directory: lookup("RHEMON_REDACTION_REGISTER_LOCAL_DIRECTORY")
                    .ok_or(ConfigError::MissingValue(
                        "RHEMON_REDACTION_REGISTER_LOCAL_DIRECTORY",
                    ))?
                    .into(),
            },
            Some("s3") => {
                RedactionRegisterLocation::S3(RedactionRegisterS3Config::from_lookup(lookup)?)
            }
            Some(other) => {
                return Err(ConfigError::InvalidValue {
                    name: "RHEMON_REDACTION_REGISTER_STORAGE",
                    reason: format!("expected `local` or `s3`, got `{other}`"),
                });
            }
        };
        let retention = retention_days
            .checked_mul(SECONDS_PER_DAY)
            .map(Duration::from_secs)
            .ok_or_else(|| ConfigError::InvalidValue {
                name: "RHEMON_REDACTION_REGISTER_RETENTION_DAYS",
                reason: "is too large".to_owned(),
            })?;
        Ok(Some(Self {
            location,
            retention,
        }))
    }
}

fn reject_unused_register_variables(
    lookup: &impl Fn(&str) -> Option<String>,
) -> Result<(), ConfigError> {
    const SETTINGS: [&str; 7] = [
        "RHEMON_REDACTION_REGISTER_LOCAL_DIRECTORY",
        "RHEMON_REDACTION_REGISTER_S3_BUCKET",
        "RHEMON_REDACTION_REGISTER_S3_PREFIX",
        "RHEMON_REDACTION_REGISTER_S3_REGION",
        "RHEMON_REDACTION_REGISTER_S3_ENDPOINT",
        "RHEMON_REDACTION_REGISTER_S3_ACCESS_KEY_ID",
        "RHEMON_REDACTION_REGISTER_S3_SECRET_ACCESS_KEY",
    ];
    if SETTINGS.iter().any(|name| lookup(name).is_some()) {
        return Err(ConfigError::InvalidValue {
            name: "RHEMON_REDACTION_REGISTER_STORAGE",
            reason: format!(
                "must be `local` or `s3` because other {REDACTION_REGISTER_VARIABLE_PREFIX}* \
                 variables are set"
            ),
        });
    }
    Ok(())
}

impl RedactionRegisterS3Config {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let required = |name: &'static str| lookup(name).ok_or(ConfigError::MissingValue(name));
        let endpoint = lookup("RHEMON_REDACTION_REGISTER_S3_ENDPOINT");
        if let Some(endpoint) = &endpoint {
            require_http_endpoint("RHEMON_REDACTION_REGISTER_S3_ENDPOINT", endpoint)?;
        }
        let prefix = lookup("RHEMON_REDACTION_REGISTER_S3_PREFIX").unwrap_or_default();
        let prefix = prefix.trim_matches('/').to_owned();
        if prefix
            .split('/')
            .any(|segment| matches!(segment, "." | ".."))
        {
            return Err(ConfigError::InvalidValue {
                name: "RHEMON_REDACTION_REGISTER_S3_PREFIX",
                reason: "must not contain . or .. segments".to_owned(),
            });
        }
        Ok(Self {
            storage: S3StorageConfig {
                bucket: required("RHEMON_REDACTION_REGISTER_S3_BUCKET")?,
                region: lookup("RHEMON_REDACTION_REGISTER_S3_REGION")
                    .unwrap_or_else(|| DEFAULT_REDACTION_REGISTER_S3_REGION.to_owned()),
                endpoint,
                access_key_id: required("RHEMON_REDACTION_REGISTER_S3_ACCESS_KEY_ID")?,
                secret_access_key: required("RHEMON_REDACTION_REGISTER_S3_SECRET_ACCESS_KEY")?,
                virtual_hosted_style: parse_or_default(
                    lookup,
                    "RHEMON_REDACTION_REGISTER_S3_VIRTUAL_HOSTED_STYLE",
                    false,
                )?,
            },
            prefix,
        })
    }
}

impl RedactionRegisterLocation {
    fn require_distinct_from(&self, media: &MediaStorageConfig) -> Result<(), ConfigError> {
        let overlaps = match (self, media) {
            (Self::Local { directory }, MediaStorageConfig::Local { directory: media }) => {
                directories_overlap(directory, media)
            }
            (Self::S3(register), MediaStorageConfig::S3(media)) => {
                same_bucket_location(&register.storage, media)
            }
            _ => false,
        };
        if overlaps {
            return Err(ConfigError::InvalidValue {
                name: "RHEMON_REDACTION_REGISTER_STORAGE",
                reason: "the register must not share or contain the media storage location"
                    .to_owned(),
            });
        }
        Ok(())
    }
}

fn directories_overlap(first: &std::path::Path, second: &std::path::Path) -> bool {
    let (first, second) = (resolve_directory(first), resolve_directory(second));
    first.starts_with(&second) || second.starts_with(&first)
}

fn resolve_directory(path: &std::path::Path) -> PathBuf {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut resolved = PathBuf::new();
    for component in absolute.components() {
        match component {
            std::path::Component::ParentDir => {
                resolved.pop();
            }
            std::path::Component::CurDir => {}
            std::path::Component::Prefix(_) | std::path::Component::RootDir => {
                resolved.push(component);
            }
            std::path::Component::Normal(name) => {
                resolved.push(name);
                if let Ok(canonical) = resolved.canonicalize() {
                    resolved = canonical;
                }
            }
        }
    }
    resolved
}

#[derive(PartialEq, Eq)]
struct BucketLocation {
    host: String,
    port: Option<u16>,
}

fn same_bucket_location(first: &S3StorageConfig, second: &S3StorageConfig) -> bool {
    bucket_location(first) == bucket_location(second)
}

fn bucket_location(storage: &S3StorageConfig) -> BucketLocation {
    let Some(endpoint) = storage.endpoint.as_deref() else {
        return aws_location(&storage.bucket);
    };
    let bucket_host = |host: String| {
        if storage.virtual_hosted_style {
            host
        } else {
            format!("{}.{host}", storage.bucket)
        }
    };
    let parsed = Url::parse(endpoint.trim())
        .or_else(|_| Url::parse(&format!("https://{}", endpoint.trim())));
    let Ok(url) = parsed else {
        return BucketLocation {
            host: bucket_host(endpoint.trim().to_ascii_lowercase()),
            port: None,
        };
    };
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    if host.ends_with(".amazonaws.com") || host.ends_with(".amazonaws.com.cn") {
        let embedded_bucket = host
            .split_once(".s3")
            .map(|(bucket, _)| bucket.to_owned())
            .filter(|bucket| !bucket.is_empty());
        return aws_location(embedded_bucket.as_deref().unwrap_or(&storage.bucket));
    }
    BucketLocation {
        host: bucket_host(host),
        port: url.port_or_known_default(),
    }
}

fn aws_location(bucket: &str) -> BucketLocation {
    BucketLocation {
        host: format!("{bucket}.{AWS_ENDPOINT}"),
        port: None,
    }
}

impl SearchConfig {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        match lookup("RHEMON_SEARCH_PROVIDER").as_deref() {
            None | Some("disabled") => Ok(Self::Disabled),
            Some("opensearch") => OpenSearchConfig::from_lookup(lookup).map(Self::OpenSearch),
            Some(other) => Err(ConfigError::InvalidValue {
                name: "RHEMON_SEARCH_PROVIDER",
                reason: format!("expected `disabled` or `opensearch`, got `{other}`"),
            }),
        }
    }
}

impl OpenSearchConfig {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let url = lookup("RHEMON_OPENSEARCH_URL")
            .ok_or(ConfigError::MissingValue("RHEMON_OPENSEARCH_URL"))?;
        let url = parse_opensearch_url(&url)?;
        let credentials = match (
            lookup("RHEMON_OPENSEARCH_USERNAME"),
            lookup("RHEMON_OPENSEARCH_PASSWORD"),
        ) {
            (None, None) => None,
            (Some(username), Some(password)) => Some(OpenSearchCredentials { username, password }),
            (None, Some(_)) => {
                return Err(ConfigError::MissingValue("RHEMON_OPENSEARCH_USERNAME"));
            }
            (Some(_), None) => {
                return Err(ConfigError::MissingValue("RHEMON_OPENSEARCH_PASSWORD"));
            }
        };
        if credentials.is_some() && url.scheme() != "https" && !is_loopback_url(&url) {
            return Err(ConfigError::InvalidValue {
                name: "RHEMON_OPENSEARCH_URL",
                reason: "must use https when credentials are configured".to_owned(),
            });
        }
        let index_prefix = lookup("RHEMON_OPENSEARCH_INDEX_PREFIX")
            .unwrap_or_else(|| DEFAULT_OPENSEARCH_INDEX_PREFIX.to_owned());
        if !is_valid_index_prefix(&index_prefix) {
            return Err(ConfigError::InvalidValue {
                name: "RHEMON_OPENSEARCH_INDEX_PREFIX",
                reason: format!(
                    "must start with a lowercase letter or digit, contain only lowercase letters, \
                     digits, `-` and `_`, and have at most {MAX_OPENSEARCH_INDEX_PREFIX_LENGTH} \
                     characters"
                ),
            });
        }
        let ca_certificate = lookup("RHEMON_OPENSEARCH_CA_CERTIFICATE_FILE");
        if ca_certificate
            .as_ref()
            .is_some_and(|path| path.trim().is_empty())
        {
            return Err(ConfigError::InvalidValue {
                name: "RHEMON_OPENSEARCH_CA_CERTIFICATE_FILE",
                reason: "must not be empty".to_owned(),
            });
        }
        Ok(Self {
            url,
            credentials,
            ca_certificate: ca_certificate.map(PathBuf::from),
            index_prefix,
        })
    }
}

fn parse_opensearch_url(value: &str) -> Result<Url, ConfigError> {
    let invalid = |reason: &str| ConfigError::InvalidValue {
        name: "RHEMON_OPENSEARCH_URL",
        reason: reason.to_owned(),
    };
    let mut url = Url::parse(value).map_err(|_| invalid("must be an http or https URL"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(invalid("must be an http or https URL"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(invalid(
            "must not contain credentials; use RHEMON_OPENSEARCH_USERNAME and \
             RHEMON_OPENSEARCH_PASSWORD",
        ));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(invalid("must not contain a query or fragment"));
    }
    if !url.path().ends_with('/') {
        let path = format!("{}/", url.path());
        url.set_path(&path);
    }
    Ok(url)
}

fn is_loopback_url(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(host)) => host == "localhost",
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    }
}

fn is_valid_index_prefix(prefix: &str) -> bool {
    let is_alphanumeric =
        |character: char| character.is_ascii_lowercase() || character.is_ascii_digit();
    prefix.len() <= MAX_OPENSEARCH_INDEX_PREFIX_LENGTH
        && prefix.starts_with(is_alphanumeric)
        && prefix
            .chars()
            .all(|character| is_alphanumeric(character) || matches!(character, '-' | '_'))
}

fn parse_database_role_name(value: &str) -> Result<String, ConfigError> {
    let invalid = |reason: &str| ConfigError::InvalidValue {
        name: "RHEMON_DATABASE_RUNTIME_ROLE",
        reason: reason.to_owned(),
    };
    let role = value.trim();
    if role.is_empty() {
        return Err(invalid("must not be empty"));
    }
    if role.len() > MAX_DATABASE_ROLE_NAME_BYTES {
        return Err(invalid("must be at most 63 bytes"));
    }
    if role.chars().any(char::is_control) {
        return Err(invalid("must not contain control characters"));
    }
    Ok(role.to_owned())
}

impl DatabaseConfig {
    fn from_lookup(
        lookup: &impl Fn(&str) -> Option<String>,
        local_development: bool,
    ) -> Result<Self, ConfigError> {
        let url = lookup(DATABASE_URL_VARIABLE)
            .ok_or(ConfigError::MissingValue(DATABASE_URL_VARIABLE))?;
        let migration_url = match lookup("RHEMON_MIGRATION_DATABASE_URL") {
            Some(migration_url) => Some(migration_url),
            None if local_development => Some(url.clone()),
            None => None,
        };
        let runtime_role = lookup("RHEMON_DATABASE_RUNTIME_ROLE")
            .map(|role| parse_database_role_name(&role))
            .transpose()?;
        let max_connections = parse_or_default(
            lookup,
            "RHEMON_DATABASE_MAX_CONNECTIONS",
            DEFAULT_DATABASE_MAX_CONNECTIONS,
        )?;
        let acquire_timeout_seconds = parse_or_default(
            lookup,
            "RHEMON_DATABASE_ACQUIRE_TIMEOUT_SECONDS",
            DEFAULT_DATABASE_ACQUIRE_TIMEOUT_SECONDS,
        )?;
        let run_migrations = parse_or_default(lookup, "RHEMON_DATABASE_RUN_MIGRATIONS", true)?;

        require_positive("RHEMON_DATABASE_MAX_CONNECTIONS", max_connections.into())?;
        require_positive(
            "RHEMON_DATABASE_ACQUIRE_TIMEOUT_SECONDS",
            acquire_timeout_seconds,
        )?;

        Ok(Self {
            url,
            max_connections,
            acquire_timeout: Duration::from_secs(acquire_timeout_seconds),
            run_migrations,
            migration_url,
            runtime_role,
            local_development,
        })
    }
}

fn parse_or_default<T>(
    lookup: &impl Fn(&str) -> Option<String>,
    name: &'static str,
    default: T,
) -> Result<T, ConfigError>
where
    T: FromStr,
    T::Err: ToString,
{
    let Some(value) = lookup(name) else {
        return Ok(default);
    };

    value
        .parse()
        .map_err(|error: T::Err| ConfigError::InvalidValue {
            name,
            reason: error.to_string(),
        })
}

fn require_positive(name: &'static str, value: u64) -> Result<(), ConfigError> {
    if value == 0 {
        return Err(ConfigError::InvalidValue {
            name,
            reason: "must be greater than zero".to_owned(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::{BTreeSet, HashMap};

    use super::*;

    const DATABASE_URL: (&str, &str) = ("DATABASE_URL", "postgres://localhost/rhemon");
    const RECIPIENT_HASH_KEY: &str =
        "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

    const REPORT_EMAIL: (&str, &str) = ("RHEMON_REPORT_EMAIL", "Reports@Rhemon.example");
    const REPORT_ENCRYPTION_KEY: (&str, &str) = (
        "RHEMON_REPORT_ENCRYPTION_KEY",
        "101112131415161718191a1b1c1d1e1f000102030405060708090a0b0c0d0e0f",
    );
    const REGISTER_STORAGE: (&str, &str) = ("RHEMON_REDACTION_REGISTER_STORAGE", "local");
    const REGISTER_DIRECTORY: (&str, &str) = (
        "RHEMON_REDACTION_REGISTER_LOCAL_DIRECTORY",
        "/var/lib/rhemon-redaction-register",
    );
    const PRODUCTION_URL: (&str, &str) = ("RHEMON_PUBLIC_APP_URL", "https://rhemon.example");

    fn config_from(variables: &[(&str, &str)]) -> Result<Config, ConfigError> {
        let variables: HashMap<String, String> = variables
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        Config::from_lookup(|name| variables.get(name).cloned())
    }

    #[test]
    fn rejects_variables_with_the_former_prefix() {
        let names = |names: &[&str]| names.iter().map(OsString::from).collect::<Vec<_>>();

        let error = reject_renamed_variables(
            names(&["ESCARP_SMTP_URL", "DATABASE_URL", "ESCARP_LOG_FORMAT"]).into_iter(),
        )
        .unwrap_err();

        assert_eq!(
            error.to_string(),
            "environment variables now start with RHEMON_ instead of ESCARP_; \
             rename ESCARP_LOG_FORMAT, ESCARP_SMTP_URL"
        );
        assert!(
            reject_renamed_variables(
                names(&["DATABASE_URL", "RHEMON_LOG_FORMAT", "MY_ESCARP_NOTE"]).into_iter()
            )
            .is_ok()
        );
    }

    fn invalid_variable_name(result: Result<Config, ConfigError>) -> &'static str {
        match result {
            Err(ConfigError::InvalidValue { name, .. }) => name,
            Err(other) => panic!("unexpected error: {other}"),
            Ok(_) => panic!("configuration was accepted"),
        }
    }

    #[test]
    fn uses_defaults_when_optional_variables_are_unset() {
        let config = config_from(&[DATABASE_URL]).unwrap();

        assert_eq!(config.bind_address, DEFAULT_BIND_ADDRESS);
        assert_eq!(config.log_format, LogFormat::Text);
        assert_eq!(
            config.database.max_connections,
            DEFAULT_DATABASE_MAX_CONNECTIONS
        );
        assert!(config.database.run_migrations);
        assert_eq!(config.trusted_proxies, TrustedProxies::default());
        assert_eq!(config.registration, RegistrationConfig::default());
        assert_eq!(
            config.email_verification,
            EmailVerificationConfig::default()
        );
        assert_eq!(config.sessions, SessionConfig::default());
        assert_eq!(config.articles, ArticleConfig::default());
        assert_eq!(config.drafts, DraftConfig::default());
        assert_eq!(config.media, MediaConfig::default());
        assert!(matches!(
            config.media_storage,
            MediaStorageConfig::Local { ref directory } if directory == &PathBuf::from("data/media")
        ));
        assert!(config.sessions.cookie_secure);
        assert!(matches!(
            config.mail.transport,
            MailTransportConfig::Disabled
        ));
        assert_eq!(
            config.registration.reservation_period,
            Duration::from_secs(24 * 3600)
        );
    }

    #[test]
    fn treats_blank_optional_variables_as_unset() {
        let requested = RefCell::new(BTreeSet::new());
        Config::from_lookup(|name| {
            requested.borrow_mut().insert(name.to_owned());
            (name == DATABASE_URL.0).then(|| DATABASE_URL.1.to_owned())
        })
        .unwrap();
        let requested = requested.into_inner();
        assert!(requested.contains("RHEMON_DATABASE_MAX_CONNECTIONS"));

        for blank in ["", " ", "\t\n"] {
            let config = Config::from_lookup(|name| {
                if name == DATABASE_URL.0 {
                    return Some(DATABASE_URL.1.to_owned());
                }
                (requested.contains(name) && !VARIABLES_REJECTED_WHEN_BLANK.contains(&name))
                    .then(|| blank.to_owned())
            })
            .unwrap();
            let unset = config_from(&[DATABASE_URL]).unwrap();

            assert_eq!(config.bind_address, unset.bind_address);
            assert_eq!(config.log_format, unset.log_format);
            assert_eq!(config.trusted_proxies, unset.trusted_proxies);
            assert_eq!(
                config.database.max_connections,
                unset.database.max_connections
            );
            assert_eq!(config.database.migration_url, unset.database.migration_url);
            assert!(config.database.run_migrations);
            assert_eq!(config.registration, unset.registration);
            assert_eq!(config.email_verification, unset.email_verification);
            assert_eq!(config.sessions, unset.sessions);
            assert_eq!(config.articles, unset.articles);
            assert_eq!(config.drafts, unset.drafts);
            assert_eq!(config.media, unset.media);
            assert!(matches!(
                config.media_storage,
                MediaStorageConfig::Local { ref directory }
                    if directory == &PathBuf::from("data/media")
            ));
            assert!(matches!(config.search, SearchConfig::Disabled));
            assert!(matches!(
                config.mail.transport,
                MailTransportConfig::Disabled
            ));
            assert!(config.redaction_register.is_none());
        }
    }

    #[test]
    fn rejects_blank_values_that_would_weaken_an_installation() {
        for name in VARIABLES_REJECTED_WHEN_BLANK {
            for blank in ["", "  "] {
                let result = config_from(&[
                    DATABASE_URL,
                    ("RHEMON_SEARCH_PROVIDER", "opensearch"),
                    ("RHEMON_OPENSEARCH_URL", "https://opensearch.example"),
                    (name, blank),
                ]);

                assert_eq!(invalid_variable_name(result), name);
            }
        }
    }

    #[test]
    fn rejects_values_that_are_not_valid_utf_8() {
        let variables = |name: &str| [(OsString::from(name), undecodable_value())].into_iter();

        for name in ["RHEMON_MEDIA_STORAGE", "DATABASE_URL"] {
            let error = reject_undecodable_values(variables(name)).unwrap_err();
            assert!(matches!(error, ConfigError::UndecodableValue(ref found) if found == name));
        }
        assert!(reject_undecodable_values(variables("UNRELATED")).is_ok());
    }

    #[cfg(unix)]
    fn undecodable_value() -> OsString {
        std::os::unix::ffi::OsStringExt::from_vec(vec![0xff])
    }

    #[cfg(windows)]
    fn undecodable_value() -> OsString {
        std::os::windows::ffi::OsStringExt::from_wide(&[0xd800])
    }

    #[test]
    fn migration_url_falls_back_to_database_url_only_in_local_development() {
        let local = config_from(&[DATABASE_URL]).unwrap();
        assert_eq!(local.database.migration_url().unwrap(), DATABASE_URL.1);

        let explicit = config_from(&[
            DATABASE_URL,
            (
                "RHEMON_MIGRATION_DATABASE_URL",
                "postgres://owner@db/rhemon",
            ),
        ])
        .unwrap();
        assert_eq!(
            explicit.database.migration_url().unwrap(),
            "postgres://owner@db/rhemon"
        );

        let production = config_from(&[
            DATABASE_URL,
            PRODUCTION_URL,
            REPORT_EMAIL,
            REPORT_ENCRYPTION_KEY,
            REGISTER_STORAGE,
            REGISTER_DIRECTORY,
        ])
        .unwrap();
        assert!(!production.database.local_development);
        assert!(matches!(
            production.database.migration_url(),
            Err(ConfigError::RequiredOutsideLocalDevelopment(
                "RHEMON_MIGRATION_DATABASE_URL"
            ))
        ));
    }

    #[test]
    fn reads_and_validates_the_runtime_role() {
        let unset = config_from(&[DATABASE_URL]).unwrap();
        assert_eq!(unset.database.runtime_role, None);

        let set =
            config_from(&[DATABASE_URL, ("RHEMON_DATABASE_RUNTIME_ROLE", " api_rt ")]).unwrap();
        assert_eq!(set.database.runtime_role.as_deref(), Some("api_rt"));

        let too_long = "r".repeat(MAX_DATABASE_ROLE_NAME_BYTES + 1);
        for value in ["", "  ", "bad\nrole", too_long.as_str()] {
            let result = config_from(&[DATABASE_URL, ("RHEMON_DATABASE_RUNTIME_ROLE", value)]);
            assert_eq!(
                invalid_variable_name(result),
                "RHEMON_DATABASE_RUNTIME_ROLE"
            );
        }
    }

    #[test]
    fn reads_values_from_variables() {
        let config = config_from(&[
            DATABASE_URL,
            ("RHEMON_API_BIND_ADDRESS", "0.0.0.0:9000"),
            ("RHEMON_LOG_FORMAT", "json"),
            ("RHEMON_DATABASE_MAX_CONNECTIONS", "4"),
            ("RHEMON_DATABASE_ACQUIRE_TIMEOUT_SECONDS", "2"),
            ("RHEMON_DATABASE_RUN_MIGRATIONS", "false"),
            ("RHEMON_TRUSTED_PROXIES", "10.0.0.0/8, 127.0.0.1"),
            ("RHEMON_REGISTRATION_RESERVATION_HOURS", "48"),
            ("RHEMON_REGISTRATION_RATE_LIMIT_REQUESTS", "3"),
            ("RHEMON_REGISTRATION_RATE_LIMIT_WINDOW_SECONDS", "60"),
            ("RHEMON_PASSWORD_HASHING_CONCURRENCY", "2"),
            ("RHEMON_PASSWORD_HASHING_QUEUE_LIMIT", "0"),
            ("RHEMON_PASSWORD_HASHING_MAX_WAIT_SECONDS", "3"),
        ])
        .unwrap();

        assert_eq!(config.bind_address, "0.0.0.0:9000".parse().unwrap());
        assert_eq!(config.log_format, LogFormat::Json);
        assert_eq!(config.database.url, DATABASE_URL.1);
        assert_eq!(config.database.max_connections, 4);
        assert_eq!(config.database.acquire_timeout, Duration::from_secs(2));
        assert!(!config.database.run_migrations);
        assert_eq!(
            config.trusted_proxies,
            "10.0.0.0/8,127.0.0.1".parse().unwrap()
        );
        assert_eq!(
            config.registration,
            RegistrationConfig {
                reservation_period: Duration::from_secs(48 * 3600),
                rate_limit_requests: 3,
                rate_limit_window: Duration::from_secs(60),
                password_hashing_concurrency: NonZeroUsize::new(2).unwrap(),
                password_hashing_queue_limit: 0,
                password_hashing_max_wait: Duration::from_secs(3),
            }
        );
    }

    #[test]
    fn requires_database_url() {
        for variables in [&[][..], &[("DATABASE_URL", "")], &[("DATABASE_URL", " ")]] {
            assert!(matches!(
                config_from(variables),
                Err(ConfigError::MissingValue("DATABASE_URL"))
            ));
        }
    }

    #[test]
    fn rejects_unparsable_values() {
        let result = config_from(&[DATABASE_URL, ("RHEMON_LOG_FORMAT", "yaml")]);

        assert_eq!(invalid_variable_name(result), "RHEMON_LOG_FORMAT");
    }

    #[test]
    fn rejects_zero_database_connections() {
        let result = config_from(&[DATABASE_URL, ("RHEMON_DATABASE_MAX_CONNECTIONS", "0")]);

        assert_eq!(
            invalid_variable_name(result),
            "RHEMON_DATABASE_MAX_CONNECTIONS"
        );
    }

    #[test]
    fn rejects_zero_registration_limits() {
        for name in [
            "RHEMON_REGISTRATION_RESERVATION_HOURS",
            "RHEMON_REGISTRATION_RATE_LIMIT_REQUESTS",
            "RHEMON_REGISTRATION_RATE_LIMIT_WINDOW_SECONDS",
            "RHEMON_PASSWORD_HASHING_CONCURRENCY",
            "RHEMON_PASSWORD_HASHING_MAX_WAIT_SECONDS",
        ] {
            let result = config_from(&[DATABASE_URL, (name, "0")]);

            assert_eq!(invalid_variable_name(result), name);
        }
    }

    #[test]
    fn reads_email_verification_settings() {
        let config = config_from(&[
            DATABASE_URL,
            ("RHEMON_PUBLIC_APP_URL", "https://rhemon.example/wiki/"),
            REPORT_EMAIL,
            REPORT_ENCRYPTION_KEY,
            REGISTER_STORAGE,
            REGISTER_DIRECTORY,
            ("RHEMON_EMAIL_VERIFICATION_RECIPIENT_LIMIT", "2"),
            ("RHEMON_EMAIL_VERIFICATION_ACCOUNT_LIMIT", "1"),
            ("RHEMON_EMAIL_VERIFICATION_LIMIT_WINDOW_SECONDS", "600"),
            ("RHEMON_EMAIL_VERIFICATION_RATE_LIMIT_REQUESTS", "4"),
            ("RHEMON_EMAIL_VERIFICATION_RESEND_QUEUE_CAPACITY", "8"),
            ("RHEMON_REGISTRATION_CLEANUP_INTERVAL_SECONDS", "60"),
            ("RHEMON_EMAIL_VERIFICATION_HASH_KEY", RECIPIENT_HASH_KEY),
            ("RHEMON_MAIL_TRANSPORT", "smtp"),
            ("RHEMON_SMTP_URL", "smtps://user:secret@smtp.example:465"),
            ("RHEMON_MAIL_FROM", "Rhemon <noreply@rhemon.example>"),
            ("RHEMON_MAIL_REPLY_TO", "Rhemon <contact@rhemon.example>"),
        ])
        .unwrap();

        assert_eq!(
            config.email_verification,
            EmailVerificationConfig {
                public_app_url: "https://rhemon.example/wiki".to_owned(),
                recipient_limit: 2,
                account_limit: 1,
                limit_window: Duration::from_secs(600),
                rate_limit_requests: 4,
                resend_queue_capacity: NonZeroUsize::new(8).unwrap(),
                cleanup_interval: Duration::from_secs(60),
                recipient_hash_key: Some(RecipientHashKey::from_hex(RECIPIENT_HASH_KEY).unwrap()),
            }
        );
        assert!(matches!(
            config.mail.transport,
            MailTransportConfig::Smtp { ref url } if url == "smtps://user:secret@smtp.example:465"
        ));
        assert_eq!(
            config.mail.sender.as_deref(),
            Some("Rhemon <noreply@rhemon.example>")
        );
        assert_eq!(
            config.mail.reply_to.as_deref(),
            Some("Rhemon <contact@rhemon.example>")
        );
    }

    #[test]
    fn requires_transport_settings_when_mail_is_enabled() {
        let cases = [
            (vec![("RHEMON_MAIL_TRANSPORT", "smtp")], "RHEMON_SMTP_URL"),
            (
                vec![("RHEMON_MAIL_TRANSPORT", "smtp"), ("RHEMON_SMTP_URL", " ")],
                "RHEMON_SMTP_URL",
            ),
            (
                vec![
                    ("RHEMON_MAIL_TRANSPORT", "smtp"),
                    ("RHEMON_SMTP_URL", "smtps://mail.example"),
                    ("RHEMON_MAIL_FROM", ""),
                ],
                "RHEMON_MAIL_FROM",
            ),
            (
                vec![("RHEMON_MAIL_TRANSPORT", "file")],
                "RHEMON_EMAIL_VERIFICATION_HASH_KEY",
            ),
            (
                vec![
                    ("RHEMON_MAIL_TRANSPORT", "file"),
                    ("RHEMON_EMAIL_VERIFICATION_HASH_KEY", ""),
                ],
                "RHEMON_EMAIL_VERIFICATION_HASH_KEY",
            ),
        ];

        for (variables, missing) in cases {
            let mut variables = variables;
            variables.push(DATABASE_URL);
            let result = config_from(&variables);

            assert!(
                matches!(result, Err(ConfigError::MissingValue(name)) if name == missing),
                "{missing}"
            );
        }
    }

    #[test]
    fn defaults_the_directory_and_sender_of_the_file_transport() {
        for blank in [None, Some(""), Some("  ")] {
            let mut variables = vec![
                DATABASE_URL,
                ("RHEMON_MAIL_TRANSPORT", "file"),
                ("RHEMON_EMAIL_VERIFICATION_HASH_KEY", RECIPIENT_HASH_KEY),
            ];
            if let Some(blank) = blank {
                variables.push(("RHEMON_MAIL_FILE_DIRECTORY", blank));
                variables.push(("RHEMON_MAIL_FROM", blank));
                variables.push(("RHEMON_MAIL_REPLY_TO", blank));
            }
            let mail = config_from(&variables).unwrap().mail;

            assert!(matches!(
                mail.transport,
                MailTransportConfig::File { ref directory }
                    if directory == &PathBuf::from("mail-outbox")
            ));
            assert_eq!(mail.sender.as_deref(), Some("Rhemon <noreply@localhost>"));
            assert_eq!(mail.reply_to, None);
        }
        assert!(
            DEFAULT_MAIL_FILE_SENDER
                .parse::<lettre::message::Mailbox>()
                .is_ok()
        );
    }

    #[test]
    fn rejects_invalid_mail_settings() {
        let cases = [
            ("RHEMON_MAIL_TRANSPORT", "sendmail"),
            ("RHEMON_PUBLIC_APP_URL", "rhemon.example"),
            ("RHEMON_PUBLIC_APP_URL", "ftp://rhemon.example"),
            ("RHEMON_PUBLIC_APP_URL", "https://rhemon.example/?next=/"),
            ("RHEMON_PUBLIC_APP_URL", "https://rhemon.example/#top"),
            ("RHEMON_EMAIL_VERIFICATION_RECIPIENT_LIMIT", "0"),
            ("RHEMON_EMAIL_VERIFICATION_ACCOUNT_LIMIT", "0"),
            ("RHEMON_EMAIL_VERIFICATION_LIMIT_WINDOW_SECONDS", "0"),
            ("RHEMON_EMAIL_VERIFICATION_RATE_LIMIT_REQUESTS", "0"),
            ("RHEMON_EMAIL_VERIFICATION_RESEND_QUEUE_CAPACITY", "0"),
            ("RHEMON_EMAIL_VERIFICATION_HASH_KEY", "too-short"),
            ("RHEMON_EMAIL_VERIFICATION_HASH_KEY", "abcd"),
            ("RHEMON_REGISTRATION_CLEANUP_INTERVAL_SECONDS", "0"),
        ];

        for (name, value) in cases {
            let result = config_from(&[DATABASE_URL, (name, value)]);

            assert_eq!(invalid_variable_name(result), name, "{value}");
        }
    }

    #[test]
    fn reads_session_settings() {
        let config = config_from(&[
            DATABASE_URL,
            ("RHEMON_SESSION_IDLE_TIMEOUT_SECONDS", "600"),
            ("RHEMON_SESSION_LIFETIME_SECONDS", "3600"),
            ("RHEMON_SESSION_MAX_PER_USER", "5"),
            ("RHEMON_SESSION_COOKIE_SECURE", "false"),
            ("RHEMON_SESSION_CLEANUP_INTERVAL_SECONDS", "30"),
            ("RHEMON_LOGIN_RATE_LIMIT_REQUESTS", "7"),
            ("RHEMON_LOGIN_RATE_LIMIT_WINDOW_SECONDS", "60"),
            ("RHEMON_LOGIN_IDENTIFIER_LIMIT", "3"),
            ("RHEMON_LOGIN_IDENTIFIER_LIMIT_WINDOW_SECONDS", "120"),
        ])
        .unwrap();

        assert_eq!(
            config.sessions,
            SessionConfig {
                idle_timeout: Duration::from_secs(600),
                lifetime: Duration::from_secs(3600),
                max_per_user: 5,
                cookie_secure: false,
                cleanup_interval: Duration::from_secs(30),
                login_rate_limit_requests: 7,
                login_rate_limit_window: Duration::from_secs(60),
                login_identifier_limit: 3,
                login_identifier_limit_window: Duration::from_secs(120),
            }
        );
    }

    #[test]
    fn rejects_invalid_session_settings() {
        let cases = [
            ("RHEMON_SESSION_IDLE_TIMEOUT_SECONDS", "0"),
            ("RHEMON_SESSION_IDLE_TIMEOUT_SECONDS", "999999999"),
            ("RHEMON_SESSION_LIFETIME_SECONDS", "0"),
            ("RHEMON_SESSION_MAX_PER_USER", "0"),
            ("RHEMON_SESSION_COOKIE_SECURE", "maybe"),
            ("RHEMON_SESSION_CLEANUP_INTERVAL_SECONDS", "0"),
            ("RHEMON_LOGIN_RATE_LIMIT_REQUESTS", "0"),
            ("RHEMON_LOGIN_RATE_LIMIT_WINDOW_SECONDS", "0"),
            ("RHEMON_LOGIN_IDENTIFIER_LIMIT", "0"),
            ("RHEMON_LOGIN_IDENTIFIER_LIMIT_WINDOW_SECONDS", "0"),
        ];

        for (name, value) in cases {
            let result = config_from(&[DATABASE_URL, (name, value)]);

            assert_eq!(invalid_variable_name(result), name, "{value}");
        }
    }

    #[test]
    fn reads_article_settings() {
        let config = config_from(&[
            DATABASE_URL,
            ("RHEMON_ARTICLE_CREATION_LIMIT", "2"),
            ("RHEMON_ARTICLE_PUBLISH_LIMIT", "9"),
            ("RHEMON_ARTICLE_LIMIT_WINDOW_SECONDS", "60"),
            ("RHEMON_ARTICLE_SNAPSHOT_QUOTA_BYTES", "1048576"),
            ("RHEMON_ARTICLE_SNAPSHOT_QUOTA_WINDOW_SECONDS", "600"),
            ("RHEMON_ARTICLE_DOCUMENT_WRITE_CONCURRENCY", "1"),
        ])
        .unwrap();

        assert_eq!(
            config.articles,
            ArticleConfig {
                creation_limit: 2,
                publish_limit: 9,
                limit_window: Duration::from_secs(60),
                snapshot_quota_bytes: 1_048_576,
                snapshot_quota_window: Duration::from_secs(600),
                document_write_concurrency: NonZeroUsize::MIN,
            }
        );
    }

    #[test]
    fn rejects_invalid_article_settings() {
        let cases = [
            ("RHEMON_ARTICLE_CREATION_LIMIT", "0"),
            ("RHEMON_ARTICLE_PUBLISH_LIMIT", "0"),
            ("RHEMON_ARTICLE_LIMIT_WINDOW_SECONDS", "0"),
            ("RHEMON_ARTICLE_SNAPSHOT_QUOTA_BYTES", "0"),
            ("RHEMON_ARTICLE_SNAPSHOT_QUOTA_WINDOW_SECONDS", "0"),
            ("RHEMON_ARTICLE_DOCUMENT_WRITE_CONCURRENCY", "0"),
            ("RHEMON_ARTICLE_PUBLISH_LIMIT", "many"),
        ];

        for (name, value) in cases {
            let result = config_from(&[DATABASE_URL, (name, value)]);

            assert_eq!(invalid_variable_name(result), name, "{value}");
        }
    }

    #[test]
    fn reads_bot_settings() {
        let defaults = config_from(&[DATABASE_URL]).unwrap();
        assert_eq!(defaults.bots, BotConfig::default());
        assert_eq!(defaults.bots.bots_per_account, 5);
        assert_eq!(defaults.bots.article_cooldown, Duration::from_secs(600));

        let config = config_from(&[
            DATABASE_URL,
            ("RHEMON_BOT_LIMIT_PER_ACCOUNT", "2"),
            ("RHEMON_BOT_ARTICLE_CREATION_LIMIT", "3"),
            ("RHEMON_BOT_PUBLISH_LIMIT", "4"),
            ("RHEMON_BOT_SNAPSHOT_QUOTA_BYTES", "1048576"),
            ("RHEMON_BOT_ARTICLE_COOLDOWN_SECONDS", "0"),
        ])
        .unwrap();

        assert_eq!(
            config.bots,
            BotConfig {
                bots_per_account: 2,
                article_creation_limit: 3,
                publish_limit: 4,
                snapshot_quota_bytes: 1_048_576,
                article_cooldown: Duration::ZERO,
            }
        );
    }

    #[test]
    fn rejects_invalid_bot_settings() {
        let cases = [
            ("RHEMON_BOT_LIMIT_PER_ACCOUNT", "0"),
            ("RHEMON_BOT_ARTICLE_CREATION_LIMIT", "0"),
            ("RHEMON_BOT_PUBLISH_LIMIT", "0"),
            ("RHEMON_BOT_SNAPSHOT_QUOTA_BYTES", "0"),
            ("RHEMON_BOT_ARTICLE_COOLDOWN_SECONDS", "-1"),
        ];

        for (name, value) in cases {
            let result = config_from(&[DATABASE_URL, (name, value)]);

            assert_eq!(invalid_variable_name(result), name, "{value}");
        }
    }

    #[test]
    fn reads_document_read_settings() {
        let config = config_from(&[
            DATABASE_URL,
            ("RHEMON_DOCUMENT_READ_MEMORY_BYTES", "16777216"),
        ])
        .unwrap();

        assert_eq!(config.document_reads.memory_bytes.get(), 16_777_216);
    }

    #[test]
    fn rejects_invalid_document_read_settings() {
        for value in ["0", "16777215", "much"] {
            let result = config_from(&[DATABASE_URL, ("RHEMON_DOCUMENT_READ_MEMORY_BYTES", value)]);

            assert_eq!(
                invalid_variable_name(result),
                "RHEMON_DOCUMENT_READ_MEMORY_BYTES",
                "{value}"
            );
        }
    }

    #[test]
    fn reads_draft_settings() {
        let config = config_from(&[
            DATABASE_URL,
            ("RHEMON_DRAFT_LIMIT", "5"),
            ("RHEMON_DRAFT_QUOTA_BYTES", "1048576"),
            ("RHEMON_DRAFT_SAVE_LIMIT", "10"),
            ("RHEMON_DRAFT_SAVE_LIMIT_WINDOW_SECONDS", "30"),
            ("RHEMON_DRAFT_DOCUMENT_CONCURRENCY", "1"),
        ])
        .unwrap();

        assert_eq!(
            config.drafts,
            DraftConfig {
                draft_limit: 5,
                quota_bytes: 1_048_576,
                save_limit: 10,
                save_limit_window: Duration::from_secs(30),
                document_concurrency: NonZeroUsize::MIN,
            }
        );
    }

    #[test]
    fn rejects_invalid_draft_settings() {
        let cases = [
            ("RHEMON_DRAFT_LIMIT", "0"),
            ("RHEMON_DRAFT_QUOTA_BYTES", "0"),
            ("RHEMON_DRAFT_SAVE_LIMIT", "0"),
            ("RHEMON_DRAFT_SAVE_LIMIT_WINDOW_SECONDS", "0"),
            ("RHEMON_DRAFT_DOCUMENT_CONCURRENCY", "0"),
            ("RHEMON_DRAFT_QUOTA_BYTES", "plenty"),
        ];

        for (name, value) in cases {
            let result = config_from(&[DATABASE_URL, (name, value)]);

            assert_eq!(invalid_variable_name(result), name, "{value}");
        }
    }

    #[test]
    fn allows_insecure_session_cookies_only_for_local_http_development() {
        for url in [
            "http://localhost:5173",
            "http://rhemon.localhost",
            "http://127.0.0.1:3000",
            "http://192.168.1.20:3000",
            "http://10.0.0.5",
            "http://[::1]:3000",
            "http://[fd00::5]",
        ] {
            let result = config_from(&[
                DATABASE_URL,
                ("RHEMON_PUBLIC_APP_URL", url),
                ("RHEMON_SESSION_COOKIE_SECURE", "false"),
            ]);

            assert!(!result.unwrap().sessions.cookie_secure, "{url}");
        }

        for url in [
            "https://localhost:3000",
            "https://rhemon.example",
            "http://rhemon.example",
            "http://localhost.rhemon.example",
            "http://203.0.113.10",
            "http://[2001:db8::1]",
        ] {
            let result = config_from(&[
                DATABASE_URL,
                ("RHEMON_PUBLIC_APP_URL", url),
                ("RHEMON_SESSION_COOKIE_SECURE", "false"),
            ]);

            assert_eq!(
                invalid_variable_name(result),
                "RHEMON_SESSION_COOKIE_SECURE",
                "{url}"
            );
        }
    }

    #[test]
    fn rejects_invalid_trusted_proxies() {
        let result = config_from(&[DATABASE_URL, ("RHEMON_TRUSTED_PROXIES", "proxy.local")]);

        assert_eq!(invalid_variable_name(result), "RHEMON_TRUSTED_PROXIES");
    }

    #[test]
    fn reads_s3_media_storage() {
        let config = config_from(&[
            DATABASE_URL,
            ("RHEMON_MEDIA_STORAGE", "s3"),
            ("RHEMON_MEDIA_S3_BUCKET", "rhemon-media"),
            ("RHEMON_MEDIA_S3_ENDPOINT", "https://objects.example"),
            ("RHEMON_MEDIA_S3_ACCESS_KEY_ID", "access"),
            ("RHEMON_MEDIA_S3_SECRET_ACCESS_KEY", "secret"),
            ("RHEMON_MEDIA_S3_VIRTUAL_HOSTED_STYLE", "true"),
        ])
        .unwrap();

        let MediaStorageConfig::S3(storage) = config.media_storage else {
            panic!("expected S3 storage");
        };
        assert_eq!(storage.bucket, "rhemon-media");
        assert_eq!(storage.region, DEFAULT_MEDIA_S3_REGION);
        assert_eq!(storage.endpoint.as_deref(), Some("https://objects.example"));
        assert!(storage.virtual_hosted_style);
    }

    #[test]
    fn requires_a_bucket_and_credentials_for_s3_media_storage() {
        const REQUIRED: [(&str, &str); 3] = [
            ("RHEMON_MEDIA_S3_BUCKET", "rhemon-media"),
            ("RHEMON_MEDIA_S3_ACCESS_KEY_ID", "access"),
            ("RHEMON_MEDIA_S3_SECRET_ACCESS_KEY", "secret"),
        ];

        for (missing, _) in REQUIRED {
            for replacement in [None, Some(""), Some("  ")] {
                let mut variables = vec![DATABASE_URL, ("RHEMON_MEDIA_STORAGE", "s3")];
                variables.extend(REQUIRED.into_iter().filter(|(name, _)| *name != missing));
                variables.extend(replacement.map(|value| (missing, value)));

                assert!(
                    matches!(
                        config_from(&variables),
                        Err(ConfigError::MissingValue(name)) if name == missing
                    ),
                    "{missing} {replacement:?}"
                );
            }
        }
    }

    #[test]
    fn defaults_blank_optional_s3_media_settings() {
        let config = config_from(&[
            DATABASE_URL,
            ("RHEMON_MEDIA_STORAGE", "s3"),
            ("RHEMON_MEDIA_S3_BUCKET", "rhemon-media"),
            ("RHEMON_MEDIA_S3_REGION", ""),
            ("RHEMON_MEDIA_S3_ENDPOINT", " "),
            ("RHEMON_MEDIA_S3_ACCESS_KEY_ID", "access"),
            ("RHEMON_MEDIA_S3_SECRET_ACCESS_KEY", "secret"),
            ("RHEMON_MEDIA_S3_VIRTUAL_HOSTED_STYLE", ""),
        ])
        .unwrap();

        let MediaStorageConfig::S3(storage) = config.media_storage else {
            panic!("expected S3 storage");
        };
        assert_eq!(storage.region, DEFAULT_MEDIA_S3_REGION);
        assert!(storage.endpoint.is_none());
        assert!(!storage.virtual_hosted_style);
    }

    #[test]
    fn reads_opensearch_settings() {
        let default = config_from(&[DATABASE_URL]).unwrap();
        assert!(matches!(default.search, SearchConfig::Disabled));

        let config = config_from(&[
            DATABASE_URL,
            ("RHEMON_SEARCH_PROVIDER", "opensearch"),
            (
                "RHEMON_OPENSEARCH_URL",
                "https://search.example.org:9200/cluster",
            ),
            ("RHEMON_OPENSEARCH_USERNAME", "rhemon"),
            ("RHEMON_OPENSEARCH_PASSWORD", "secret"),
            ("RHEMON_OPENSEARCH_CA_CERTIFICATE_FILE", "/run/ca.pem"),
            ("RHEMON_OPENSEARCH_INDEX_PREFIX", "wiki-1"),
        ])
        .unwrap();
        let SearchConfig::OpenSearch(search) = config.search else {
            panic!("expected OpenSearch");
        };
        assert_eq!(
            search.url.as_str(),
            "https://search.example.org:9200/cluster/"
        );
        let credentials = search.credentials.unwrap();
        assert_eq!(credentials.username, "rhemon");
        assert_eq!(credentials.password, "secret");
        assert_eq!(search.ca_certificate, Some(PathBuf::from("/run/ca.pem")));
        assert_eq!(search.index_prefix, "wiki-1");
    }

    #[test]
    fn sends_opensearch_credentials_only_over_https_or_loopback() {
        for (url, allowed) in [
            ("https://search.example.org", true),
            ("http://127.0.0.1:9200", true),
            ("http://localhost:9200", true),
            ("http://[::1]:9200", true),
            ("http://opensearch:9200", false),
            ("http://localhost.example.org", false),
            ("http://10.0.0.2:9200", false),
        ] {
            let result = config_from(&[
                DATABASE_URL,
                ("RHEMON_SEARCH_PROVIDER", "opensearch"),
                ("RHEMON_OPENSEARCH_URL", url),
                ("RHEMON_OPENSEARCH_USERNAME", "rhemon"),
                ("RHEMON_OPENSEARCH_PASSWORD", "secret"),
            ]);
            assert_eq!(result.is_ok(), allowed, "{url}");
        }
    }

    #[test]
    fn treats_blank_opensearch_settings_as_unset() {
        let blank_url = config_from(&[
            DATABASE_URL,
            ("RHEMON_SEARCH_PROVIDER", "opensearch"),
            ("RHEMON_OPENSEARCH_URL", " "),
        ]);
        assert!(matches!(
            blank_url,
            Err(ConfigError::MissingValue("RHEMON_OPENSEARCH_URL"))
        ));

        let config = config_from(&[
            DATABASE_URL,
            ("RHEMON_SEARCH_PROVIDER", "opensearch"),
            ("RHEMON_OPENSEARCH_URL", "http://opensearch:9200"),
            ("RHEMON_OPENSEARCH_USERNAME", ""),
            ("RHEMON_OPENSEARCH_PASSWORD", ""),
            ("RHEMON_OPENSEARCH_INDEX_PREFIX", " "),
        ])
        .unwrap();
        let SearchConfig::OpenSearch(search) = config.search else {
            panic!("expected OpenSearch");
        };
        assert!(search.credentials.is_none());
        assert_eq!(search.index_prefix, DEFAULT_OPENSEARCH_INDEX_PREFIX);
    }

    #[test]
    fn rejects_invalid_opensearch_settings() {
        let complete = [
            DATABASE_URL,
            ("RHEMON_SEARCH_PROVIDER", "opensearch"),
            ("RHEMON_OPENSEARCH_URL", "http://opensearch:9200"),
        ];
        assert!(config_from(&complete).is_ok());
        assert!(config_from(&complete[..2]).is_err());
        for (name, value) in [
            ("RHEMON_SEARCH_PROVIDER", "postgres"),
            ("RHEMON_OPENSEARCH_URL", "opensearch:9200"),
            ("RHEMON_OPENSEARCH_URL", "https://rhemon:secret@example.org"),
            ("RHEMON_OPENSEARCH_URL", "https://example.org/?pretty"),
            ("RHEMON_OPENSEARCH_USERNAME", "rhemon"),
            ("RHEMON_OPENSEARCH_PASSWORD", "secret"),
            ("RHEMON_OPENSEARCH_INDEX_PREFIX", "-rhemon"),
            ("RHEMON_OPENSEARCH_INDEX_PREFIX", "Rhemon"),
            ("RHEMON_OPENSEARCH_INDEX_PREFIX", "rhemon*"),
        ] {
            let mut variables: Vec<_> = complete
                .into_iter()
                .filter(|(existing, _)| *existing != name)
                .collect();
            variables.push((name, value));
            let result = config_from(&variables);
            assert!(result.is_err(), "{name}={value}");
            assert!(!result.err().unwrap().to_string().contains("secret"));
        }
    }

    #[test]
    fn rejects_invalid_media_settings() {
        for (name, value) in [
            ("RHEMON_MEDIA_STORAGE", "ftp"),
            ("RHEMON_MEDIA_MAX_UPLOAD_BYTES", "0"),
            ("RHEMON_MEDIA_MAX_UPLOAD_BYTES", "268435457"),
            ("RHEMON_MEDIA_MAX_PIXELS", "0"),
            ("RHEMON_MEDIA_ACCOUNT_UPLOAD_CONCURRENCY", "0"),
            ("RHEMON_MEDIA_PROCESSING_CONCURRENCY", "0"),
        ] {
            let result = config_from(&[DATABASE_URL, (name, value)]);

            assert_eq!(invalid_variable_name(result), name, "{name}={value}");
        }

        let result = config_from(&[
            DATABASE_URL,
            ("RHEMON_MEDIA_STORAGE", "s3"),
            ("RHEMON_MEDIA_S3_BUCKET", "rhemon-media"),
            ("RHEMON_MEDIA_S3_ENDPOINT", "objects.example"),
            ("RHEMON_MEDIA_S3_ACCESS_KEY_ID", "access"),
            ("RHEMON_MEDIA_S3_SECRET_ACCESS_KEY", "secret"),
        ]);
        assert_eq!(invalid_variable_name(result), "RHEMON_MEDIA_S3_ENDPOINT");
    }

    #[test]
    fn leaves_reports_unconfigured_in_local_development() {
        let config = config_from(&[DATABASE_URL]).unwrap();

        assert_eq!(config.reports, ReportConfig::default());
    }

    #[test]
    fn reads_report_settings() {
        let config = config_from(&[
            DATABASE_URL,
            PRODUCTION_URL,
            REPORT_EMAIL,
            (
                "RHEMON_REPORT_URL",
                " https://rhemon.example/report?lang=en ",
            ),
            REPORT_ENCRYPTION_KEY,
            REGISTER_STORAGE,
            REGISTER_DIRECTORY,
        ])
        .unwrap();

        assert_eq!(
            config.reports.email.unwrap().normalized(),
            "reports@rhemon.example"
        );
        assert_eq!(
            config.reports.url.unwrap().as_str(),
            "https://rhemon.example/report?lang=en"
        );
        assert_eq!(
            config.reports.encryption_key,
            Some(ReportEncryptionKey::from_hex(REPORT_ENCRYPTION_KEY.1).unwrap())
        );
    }

    #[test]
    fn requires_a_contact_and_a_key_outside_local_development() {
        let missing_contact = config_from(&[DATABASE_URL, PRODUCTION_URL, REPORT_ENCRYPTION_KEY]);
        let Err(error) = missing_contact else {
            panic!("configuration was accepted");
        };
        assert_eq!(
            error.to_string(),
            "RHEMON_REPORT_EMAIL or RHEMON_REPORT_URL must be set unless \
             RHEMON_PUBLIC_APP_URL is an http URL on localhost or a loopback, private or \
             link-local address"
        );

        let missing_key = config_from(&[DATABASE_URL, PRODUCTION_URL, REPORT_EMAIL]);
        let Err(error) = missing_key else {
            panic!("configuration was accepted");
        };
        assert!(
            error
                .to_string()
                .starts_with("RHEMON_REPORT_ENCRYPTION_KEY must be set unless")
        );

        assert!(
            config_from(&[
                DATABASE_URL,
                PRODUCTION_URL,
                ("RHEMON_REPORT_URL", "https://rhemon.example/report"),
                REPORT_ENCRYPTION_KEY,
                REGISTER_STORAGE,
                REGISTER_DIRECTORY,
            ])
            .is_ok()
        );
    }

    #[test]
    fn treats_empty_report_variables_as_unset() {
        let result = config_from(&[
            DATABASE_URL,
            PRODUCTION_URL,
            ("RHEMON_REPORT_EMAIL", ""),
            ("RHEMON_REPORT_URL", "  "),
            ("RHEMON_REPORT_ENCRYPTION_KEY", ""),
        ]);

        assert!(matches!(
            result,
            Err(ConfigError::RequiredOutsideLocalDevelopment(
                "RHEMON_REPORT_EMAIL or RHEMON_REPORT_URL"
            ))
        ));
        assert!(
            config_from(&[
                DATABASE_URL,
                ("RHEMON_REPORT_EMAIL", ""),
                ("RHEMON_REPORT_ENCRYPTION_KEY", ""),
            ])
            .unwrap()
            .reports
            .encryption_key
            .is_none()
        );
    }

    #[test]
    fn rejects_invalid_report_settings() {
        let cases = [
            ("RHEMON_REPORT_EMAIL", "not an address"),
            ("RHEMON_REPORT_URL", "ftp://rhemon.example/report"),
            ("RHEMON_REPORT_URL", "rhemon.example/report"),
            (
                "RHEMON_REPORT_URL",
                "https://user:secret@rhemon.example/report",
            ),
            ("RHEMON_REPORT_URL", "https://:secret@rhemon.example/report"),
            ("RHEMON_REPORT_URL", "https://rhemon.example/report#form"),
            ("RHEMON_REPORT_ENCRYPTION_KEY", "00ff"),
            ("RHEMON_REPORT_ENCRYPTION_KEY", &"zz".repeat(32)),
        ];

        for (name, value) in cases {
            let result = config_from(&[DATABASE_URL, (name, value)]);

            assert_eq!(invalid_variable_name(result), name, "{value}");
        }
    }

    #[test]
    fn allows_an_http_report_url_only_for_local_development() {
        let variables = |app_url: &'static str| {
            config_from(&[
                DATABASE_URL,
                ("RHEMON_PUBLIC_APP_URL", app_url),
                REPORT_ENCRYPTION_KEY,
                ("RHEMON_REPORT_URL", "http://localhost:3000/report"),
            ])
        };

        assert!(variables("http://localhost:3000").is_ok());
        assert_eq!(
            invalid_variable_name(variables("https://rhemon.example")),
            "RHEMON_REPORT_URL"
        );
    }

    #[test]
    fn reads_the_redaction_register_settings() {
        let unset = config_from(&[DATABASE_URL]).unwrap();
        assert!(unset.redaction_register.is_none());

        let local = config_from(&[
            DATABASE_URL,
            REGISTER_STORAGE,
            REGISTER_DIRECTORY,
            ("RHEMON_REDACTION_REGISTER_RETENTION_DAYS", "45"),
        ])
        .unwrap()
        .redaction_register
        .unwrap();
        assert_eq!(local.retention, Duration::from_secs(45 * SECONDS_PER_DAY));
        assert!(matches!(
            local.location,
            RedactionRegisterLocation::Local { ref directory }
                if directory == &PathBuf::from("/var/lib/rhemon-redaction-register")
        ));

        let s3 = config_from(&[
            DATABASE_URL,
            ("RHEMON_REDACTION_REGISTER_STORAGE", "s3"),
            ("RHEMON_REDACTION_REGISTER_S3_BUCKET", "takedowns"),
            ("RHEMON_REDACTION_REGISTER_S3_PREFIX", "/instance/"),
            ("RHEMON_REDACTION_REGISTER_S3_ACCESS_KEY_ID", "access"),
            ("RHEMON_REDACTION_REGISTER_S3_SECRET_ACCESS_KEY", "secret"),
        ])
        .unwrap()
        .redaction_register
        .unwrap();
        assert_eq!(s3.retention, Duration::from_secs(30 * SECONDS_PER_DAY));
        let RedactionRegisterLocation::S3(storage) = s3.location else {
            panic!("expected S3 storage");
        };
        assert_eq!(storage.prefix, "instance");
        assert_eq!(storage.storage.region, DEFAULT_REDACTION_REGISTER_S3_REGION);
    }

    #[test]
    fn treats_empty_redaction_register_variables_as_unset() {
        let empty_storage = config_from(&[
            DATABASE_URL,
            ("RHEMON_REDACTION_REGISTER_STORAGE", ""),
            ("RHEMON_REDACTION_REGISTER_RETENTION_DAYS", " "),
            ("RHEMON_REDACTION_REGISTER_LOCAL_DIRECTORY", ""),
            ("RHEMON_REDACTION_REGISTER_S3_BUCKET", "  "),
        ])
        .unwrap();
        assert!(empty_storage.redaction_register.is_none());

        let local = config_from(&[
            DATABASE_URL,
            REGISTER_STORAGE,
            REGISTER_DIRECTORY,
            ("RHEMON_REDACTION_REGISTER_RETENTION_DAYS", ""),
            ("RHEMON_REDACTION_REGISTER_S3_BUCKET", ""),
            ("RHEMON_REDACTION_REGISTER_S3_REGION", ""),
        ])
        .unwrap()
        .redaction_register
        .unwrap();
        assert_eq!(local.retention, Duration::from_secs(30 * SECONDS_PER_DAY));

        let s3 = config_from(&[
            DATABASE_URL,
            ("RHEMON_REDACTION_REGISTER_STORAGE", "s3"),
            ("RHEMON_REDACTION_REGISTER_S3_BUCKET", "takedowns"),
            ("RHEMON_REDACTION_REGISTER_S3_PREFIX", ""),
            ("RHEMON_REDACTION_REGISTER_S3_REGION", ""),
            ("RHEMON_REDACTION_REGISTER_S3_ENDPOINT", ""),
            ("RHEMON_REDACTION_REGISTER_S3_VIRTUAL_HOSTED_STYLE", ""),
            ("RHEMON_REDACTION_REGISTER_S3_ACCESS_KEY_ID", "access"),
            ("RHEMON_REDACTION_REGISTER_S3_SECRET_ACCESS_KEY", "secret"),
        ])
        .unwrap()
        .redaction_register
        .unwrap();
        let RedactionRegisterLocation::S3(storage) = s3.location else {
            panic!("expected S3 storage");
        };
        assert_eq!(storage.prefix, "");
        assert_eq!(storage.storage.region, DEFAULT_REDACTION_REGISTER_S3_REGION);
        assert!(storage.storage.endpoint.is_none());
        assert!(!storage.storage.virtual_hosted_style);
    }

    #[test]
    fn rejects_invalid_redaction_register_settings() {
        for days in ["29", "0", "-1", "many"] {
            let result = config_from(&[
                DATABASE_URL,
                REGISTER_STORAGE,
                REGISTER_DIRECTORY,
                ("RHEMON_REDACTION_REGISTER_RETENTION_DAYS", days),
            ]);
            assert_eq!(
                invalid_variable_name(result),
                "RHEMON_REDACTION_REGISTER_RETENTION_DAYS"
            );
        }
        assert!(matches!(
            config_from(&[DATABASE_URL, REGISTER_STORAGE]),
            Err(ConfigError::MissingValue(
                "RHEMON_REDACTION_REGISTER_LOCAL_DIRECTORY"
            ))
        ));
        assert_eq!(
            invalid_variable_name(config_from(&[DATABASE_URL, REGISTER_DIRECTORY])),
            "RHEMON_REDACTION_REGISTER_STORAGE"
        );
    }

    #[test]
    fn detects_register_directories_that_reach_the_media_storage() {
        let media = std::path::Path::new("/srv/rhemon/media");

        assert!(directories_overlap(
            std::path::Path::new("/srv/rhemon/other/../media/register"),
            media
        ));
        assert!(directories_overlap(
            std::path::Path::new("/srv/rhemon/./media"),
            media
        ));
        assert!(!directories_overlap(
            std::path::Path::new("/srv/rhemon/register"),
            media
        ));
    }

    #[cfg(unix)]
    #[test]
    fn detects_register_directories_behind_symbolic_links() {
        let root = tempfile::tempdir().unwrap();
        let media = root.path().join("media");
        std::fs::create_dir(&media).unwrap();
        let link = root.path().join("register");
        std::os::unix::fs::symlink(&media, &link).unwrap();

        assert!(directories_overlap(&link, &media));
        assert!(directories_overlap(&link.join("nested"), &media));
    }

    fn storage(bucket: &str, endpoint: Option<&str>) -> S3StorageConfig {
        S3StorageConfig {
            bucket: bucket.to_owned(),
            region: "eu-central-1".to_owned(),
            endpoint: endpoint.map(str::to_owned),
            access_key_id: "access".to_owned(),
            secret_access_key: "secret".to_owned(),
            virtual_hosted_style: false,
        }
    }

    #[test]
    fn treats_equivalent_s3_locations_as_the_same() {
        let implicit = storage("media", None);

        for endpoint in [
            "https://s3.eu-central-1.amazonaws.com/",
            "HTTPS://S3.us-east-1.amazonaws.com",
            "https://media.s3.eu-central-1.amazonaws.com",
        ] {
            assert!(
                same_bucket_location(&implicit, &storage("other", Some(endpoint)))
                    == endpoint.contains("media."),
                "{endpoint}"
            );
            assert!(same_bucket_location(
                &implicit,
                &storage("media", Some(endpoint))
            ));
        }
        assert!(same_bucket_location(
            &storage("media", Some("https://objects.example.org")),
            &storage("media", Some("HTTPS://Objects.Example.org:443/"))
        ));
        assert!(same_bucket_location(
            &storage("media", Some("http://objects.example.org")),
            &storage("media", Some("http://objects.example.org:80"))
        ));
        assert!(!same_bucket_location(
            &storage("media", Some("https://objects.example.org")),
            &storage("media", Some("https://objects.example.org:9000"))
        ));
        assert!(!same_bucket_location(
            &implicit,
            &storage("media", Some("https://objects.example.org"))
        ));
        assert!(!same_bucket_location(&implicit, &storage("register", None)));
    }

    #[test]
    fn recognizes_a_virtual_hosted_endpoint_as_the_bucket() {
        let virtual_hosted = |bucket: &str, endpoint: &str| S3StorageConfig {
            virtual_hosted_style: true,
            ..storage(bucket, Some(endpoint))
        };
        let media = virtual_hosted("media", "https://media.objects.example.org");

        for same in [
            storage("media", Some("https://objects.example.org")),
            virtual_hosted("register", "https://media.objects.example.org/"),
        ] {
            assert!(same_bucket_location(&media, &same));
        }
        for other in [
            storage("register", Some("https://objects.example.org")),
            virtual_hosted("register", "https://register.objects.example.org"),
        ] {
            assert!(!same_bucket_location(&media, &other));
        }
    }

    #[test]
    fn requires_a_register_outside_local_development() {
        let result = config_from(&[
            DATABASE_URL,
            PRODUCTION_URL,
            REPORT_EMAIL,
            REPORT_ENCRYPTION_KEY,
        ]);

        assert!(matches!(
            result,
            Err(ConfigError::RequiredOutsideLocalDevelopment(
                "RHEMON_REDACTION_REGISTER_STORAGE"
            ))
        ));
    }

    #[test]
    fn keeps_the_register_apart_from_the_media_storage() {
        let nested = config_from(&[
            DATABASE_URL,
            ("RHEMON_MEDIA_LOCAL_DIRECTORY", "/srv/rhemon/media"),
            REGISTER_STORAGE,
            (
                "RHEMON_REDACTION_REGISTER_LOCAL_DIRECTORY",
                "/srv/rhemon/media/register",
            ),
        ]);
        assert_eq!(
            invalid_variable_name(nested),
            "RHEMON_REDACTION_REGISTER_STORAGE"
        );
        let same_bucket = config_from(&[
            DATABASE_URL,
            ("RHEMON_MEDIA_STORAGE", "s3"),
            ("RHEMON_MEDIA_S3_BUCKET", "shared"),
            ("RHEMON_MEDIA_S3_ACCESS_KEY_ID", "access"),
            ("RHEMON_MEDIA_S3_SECRET_ACCESS_KEY", "secret"),
            ("RHEMON_REDACTION_REGISTER_STORAGE", "s3"),
            ("RHEMON_REDACTION_REGISTER_S3_BUCKET", "shared"),
            ("RHEMON_REDACTION_REGISTER_S3_ACCESS_KEY_ID", "access"),
            ("RHEMON_REDACTION_REGISTER_S3_SECRET_ACCESS_KEY", "secret"),
        ]);
        assert_eq!(
            invalid_variable_name(same_bucket),
            "RHEMON_REDACTION_REGISTER_STORAGE"
        );
        assert!(
            config_from(&[
                DATABASE_URL,
                ("RHEMON_MEDIA_LOCAL_DIRECTORY", "/srv/rhemon/media"),
                REGISTER_STORAGE,
                REGISTER_DIRECTORY,
            ])
            .is_ok()
        );
    }

    #[test]
    fn keeps_secrets_out_of_debug_output() {
        let config = config_from(&[DATABASE_URL, REPORT_ENCRYPTION_KEY]).unwrap();

        assert!(!format!("{:?}", config.reports).contains("1011121314"));
    }
}
