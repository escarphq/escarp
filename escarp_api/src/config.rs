// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    env,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    str::FromStr,
};

const DEFAULT_BIND_ADDRESS: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 8080);

pub struct Config {
    pub bind_address: SocketAddr,
    pub log_format: LogFormat,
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

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn config_from(variables: &[(&str, &str)]) -> Result<Config, ConfigError> {
        let variables: HashMap<String, String> = variables
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        Config::from_lookup(|name| variables.get(name).cloned())
    }

    #[test]
    fn uses_defaults_when_variables_are_unset() {
        let config = config_from(&[]).unwrap();

        assert_eq!(config.bind_address, DEFAULT_BIND_ADDRESS);
        assert_eq!(config.log_format, LogFormat::Text);
    }

    #[test]
    fn reads_values_from_variables() {
        let config = config_from(&[
            ("ESCARP_API_BIND_ADDRESS", "0.0.0.0:9000"),
            ("ESCARP_LOG_FORMAT", "json"),
        ])
        .unwrap();

        assert_eq!(config.bind_address, "0.0.0.0:9000".parse().unwrap());
        assert_eq!(config.log_format, LogFormat::Json);
    }

    #[test]
    fn rejects_invalid_values_with_variable_name() {
        let error = config_from(&[("ESCARP_LOG_FORMAT", "yaml")]).err().unwrap();

        assert!(matches!(
            error,
            ConfigError::InvalidValue {
                name: "ESCARP_LOG_FORMAT",
                ..
            }
        ));
    }
}
