// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    env,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    num::NonZeroUsize,
    str::FromStr,
    thread,
    time::Duration,
};

use crate::client_ip::TrustedProxies;

const DEFAULT_BIND_ADDRESS: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 8080);
const DEFAULT_DATABASE_MAX_CONNECTIONS: u32 = 10;
const DEFAULT_DATABASE_ACQUIRE_TIMEOUT_SECONDS: u64 = 5;
const DEFAULT_REGISTRATION_RESERVATION_HOURS: u64 = 24;
const DEFAULT_REGISTRATION_RATE_LIMIT_REQUESTS: u32 = 10;
const DEFAULT_REGISTRATION_RATE_LIMIT_WINDOW_SECONDS: u64 = 3600;
const DEFAULT_PASSWORD_HASHING_QUEUE_LIMIT: usize = 32;
const DEFAULT_PASSWORD_HASHING_MAX_WAIT_SECONDS: u64 = 5;
const SECONDS_PER_HOUR: u64 = 3600;

pub struct Config {
    pub bind_address: SocketAddr,
    pub log_format: LogFormat,
    pub trusted_proxies: TrustedProxies,
    pub database: DatabaseConfig,
    pub registration: RegistrationConfig,
}

/// Intentionally not `Debug`: the URL may contain credentials.
pub struct DatabaseConfig {
    pub url: String,
    pub max_connections: u32,
    pub acquire_timeout: Duration,
    pub run_migrations: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrationConfig {
    /// How long an unverified account keeps its username and email address.
    pub reservation_period: Duration,
    pub rate_limit_requests: u32,
    pub rate_limit_window: Duration,
    pub password_hashing_concurrency: NonZeroUsize,
    pub password_hashing_queue_limit: usize,
    pub password_hashing_max_wait: Duration,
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
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|name| env::var(name).ok())
    }

    fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        Ok(Self {
            bind_address: parse_or_default(
                &lookup,
                "ESCARP_API_BIND_ADDRESS",
                DEFAULT_BIND_ADDRESS,
            )?,
            log_format: parse_or_default(&lookup, "ESCARP_LOG_FORMAT", LogFormat::Text)?,
            trusted_proxies: parse_or_default(
                &lookup,
                "ESCARP_TRUSTED_PROXIES",
                TrustedProxies::default(),
            )?,
            database: DatabaseConfig::from_lookup(&lookup)?,
            registration: RegistrationConfig::from_lookup(&lookup)?,
        })
    }
}

impl RegistrationConfig {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let defaults = Self::default();
        let reservation_hours = parse_or_default(
            lookup,
            "ESCARP_REGISTRATION_RESERVATION_HOURS",
            DEFAULT_REGISTRATION_RESERVATION_HOURS,
        )?;
        let rate_limit_requests = parse_or_default(
            lookup,
            "ESCARP_REGISTRATION_RATE_LIMIT_REQUESTS",
            defaults.rate_limit_requests,
        )?;
        let rate_limit_window_seconds = parse_or_default(
            lookup,
            "ESCARP_REGISTRATION_RATE_LIMIT_WINDOW_SECONDS",
            DEFAULT_REGISTRATION_RATE_LIMIT_WINDOW_SECONDS,
        )?;
        let password_hashing_concurrency = parse_or_default(
            lookup,
            "ESCARP_PASSWORD_HASHING_CONCURRENCY",
            defaults.password_hashing_concurrency,
        )?;
        let password_hashing_queue_limit = parse_or_default(
            lookup,
            "ESCARP_PASSWORD_HASHING_QUEUE_LIMIT",
            defaults.password_hashing_queue_limit,
        )?;
        let password_hashing_max_wait_seconds = parse_or_default(
            lookup,
            "ESCARP_PASSWORD_HASHING_MAX_WAIT_SECONDS",
            DEFAULT_PASSWORD_HASHING_MAX_WAIT_SECONDS,
        )?;

        require_positive("ESCARP_REGISTRATION_RESERVATION_HOURS", reservation_hours)?;
        require_positive(
            "ESCARP_REGISTRATION_RATE_LIMIT_REQUESTS",
            rate_limit_requests.into(),
        )?;
        require_positive(
            "ESCARP_REGISTRATION_RATE_LIMIT_WINDOW_SECONDS",
            rate_limit_window_seconds,
        )?;
        require_positive(
            "ESCARP_PASSWORD_HASHING_MAX_WAIT_SECONDS",
            password_hashing_max_wait_seconds,
        )?;
        let reservation_seconds =
            reservation_hours
                .checked_mul(SECONDS_PER_HOUR)
                .ok_or_else(|| ConfigError::InvalidValue {
                    name: "ESCARP_REGISTRATION_RESERVATION_HOURS",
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

impl DatabaseConfig {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let url = lookup("DATABASE_URL").ok_or(ConfigError::MissingValue("DATABASE_URL"))?;
        let max_connections = parse_or_default(
            lookup,
            "ESCARP_DATABASE_MAX_CONNECTIONS",
            DEFAULT_DATABASE_MAX_CONNECTIONS,
        )?;
        let acquire_timeout_seconds = parse_or_default(
            lookup,
            "ESCARP_DATABASE_ACQUIRE_TIMEOUT_SECONDS",
            DEFAULT_DATABASE_ACQUIRE_TIMEOUT_SECONDS,
        )?;
        let run_migrations = parse_or_default(lookup, "ESCARP_DATABASE_RUN_MIGRATIONS", true)?;

        require_positive("ESCARP_DATABASE_MAX_CONNECTIONS", max_connections.into())?;
        require_positive(
            "ESCARP_DATABASE_ACQUIRE_TIMEOUT_SECONDS",
            acquire_timeout_seconds,
        )?;

        Ok(Self {
            url,
            max_connections,
            acquire_timeout: Duration::from_secs(acquire_timeout_seconds),
            run_migrations,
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
    use std::collections::HashMap;

    use super::*;

    const DATABASE_URL: (&str, &str) = ("DATABASE_URL", "postgres://localhost/escarp");

    fn config_from(variables: &[(&str, &str)]) -> Result<Config, ConfigError> {
        let variables: HashMap<String, String> = variables
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        Config::from_lookup(|name| variables.get(name).cloned())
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
            config.registration.reservation_period,
            Duration::from_secs(24 * 3600)
        );
    }

    #[test]
    fn reads_values_from_variables() {
        let config = config_from(&[
            DATABASE_URL,
            ("ESCARP_API_BIND_ADDRESS", "0.0.0.0:9000"),
            ("ESCARP_LOG_FORMAT", "json"),
            ("ESCARP_DATABASE_MAX_CONNECTIONS", "4"),
            ("ESCARP_DATABASE_ACQUIRE_TIMEOUT_SECONDS", "2"),
            ("ESCARP_DATABASE_RUN_MIGRATIONS", "false"),
            ("ESCARP_TRUSTED_PROXIES", "10.0.0.0/8, 127.0.0.1"),
            ("ESCARP_REGISTRATION_RESERVATION_HOURS", "48"),
            ("ESCARP_REGISTRATION_RATE_LIMIT_REQUESTS", "3"),
            ("ESCARP_REGISTRATION_RATE_LIMIT_WINDOW_SECONDS", "60"),
            ("ESCARP_PASSWORD_HASHING_CONCURRENCY", "2"),
            ("ESCARP_PASSWORD_HASHING_QUEUE_LIMIT", "0"),
            ("ESCARP_PASSWORD_HASHING_MAX_WAIT_SECONDS", "3"),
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
        let result = config_from(&[]);

        assert!(matches!(
            result,
            Err(ConfigError::MissingValue("DATABASE_URL"))
        ));
    }

    #[test]
    fn rejects_unparsable_values() {
        let result = config_from(&[DATABASE_URL, ("ESCARP_LOG_FORMAT", "yaml")]);

        assert_eq!(invalid_variable_name(result), "ESCARP_LOG_FORMAT");
    }

    #[test]
    fn rejects_zero_database_connections() {
        let result = config_from(&[DATABASE_URL, ("ESCARP_DATABASE_MAX_CONNECTIONS", "0")]);

        assert_eq!(
            invalid_variable_name(result),
            "ESCARP_DATABASE_MAX_CONNECTIONS"
        );
    }

    #[test]
    fn rejects_zero_registration_limits() {
        for name in [
            "ESCARP_REGISTRATION_RESERVATION_HOURS",
            "ESCARP_REGISTRATION_RATE_LIMIT_REQUESTS",
            "ESCARP_REGISTRATION_RATE_LIMIT_WINDOW_SECONDS",
            "ESCARP_PASSWORD_HASHING_CONCURRENCY",
            "ESCARP_PASSWORD_HASHING_MAX_WAIT_SECONDS",
        ] {
            let result = config_from(&[DATABASE_URL, (name, "0")]);

            assert_eq!(invalid_variable_name(result), name);
        }
    }

    #[test]
    fn rejects_invalid_trusted_proxies() {
        let result = config_from(&[DATABASE_URL, ("ESCARP_TRUSTED_PROXIES", "proxy.local")]);

        assert_eq!(invalid_variable_name(result), "ESCARP_TRUSTED_PROXIES");
    }
}
