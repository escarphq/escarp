// SPDX-License-Identifier: AGPL-3.0-only

use std::{net::IpAddr, str::FromStr};

use axum::http::{HeaderMap, HeaderName};
use ipnet::IpNet;

const X_FORWARDED_FOR: HeaderName = HeaderName::from_static("x-forwarded-for");

/// Reverse proxies whose `X-Forwarded-For` header is trusted. Forwarded
/// headers from any other peer are ignored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrustedProxies(Vec<IpNet>);

#[derive(Debug, thiserror::Error)]
#[error("expected a comma-separated list of IP addresses or networks, got `{0}`")]
pub struct TrustedProxiesError(String);

impl FromStr for TrustedProxies {
    type Err = TrustedProxiesError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        value
            .split(',')
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .map(|entry| {
                entry
                    .parse::<IpNet>()
                    .or_else(|_| entry.parse::<IpAddr>().map(IpNet::from))
                    .map_err(|_| TrustedProxiesError(entry.to_owned()))
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }
}

impl TrustedProxies {
    /// Walks the forwarded chain from the nearest hop and returns the first
    /// address that is not a trusted proxy.
    pub fn resolve_client_ip(&self, peer: IpAddr, headers: &HeaderMap) -> IpAddr {
        let mut client = peer.to_canonical();
        if !self.is_trusted(client) {
            return client;
        }

        let forwarded: Vec<&str> = headers
            .get_all(X_FORWARDED_FOR)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(','))
            .collect();

        for entry in forwarded.into_iter().rev() {
            let Ok(address) = entry.trim().parse::<IpAddr>() else {
                break;
            };
            client = address.to_canonical();
            if !self.is_trusted(client) {
                break;
            }
        }
        client
    }

    fn is_trusted(&self, address: IpAddr) -> bool {
        self.0.iter().any(|network| network.contains(&address))
    }
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    fn ip(value: &str) -> IpAddr {
        value.parse().unwrap()
    }

    fn forwarded_for(values: &[&str]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for value in values {
            headers.append(X_FORWARDED_FOR, HeaderValue::from_str(value).unwrap());
        }
        headers
    }

    #[test]
    fn ignores_forwarded_headers_from_untrusted_peers() {
        let proxies: TrustedProxies = "10.0.0.0/8".parse().unwrap();
        let headers = forwarded_for(&["198.51.100.7"]);

        let client = proxies.resolve_client_ip(ip("203.0.113.9"), &headers);

        assert_eq!(client, ip("203.0.113.9"));
    }

    #[test]
    fn ignores_forwarded_headers_without_trusted_proxies() {
        let headers = forwarded_for(&["198.51.100.7"]);

        let client = TrustedProxies::default().resolve_client_ip(ip("10.0.0.2"), &headers);

        assert_eq!(client, ip("10.0.0.2"));
    }

    #[test]
    fn uses_nearest_untrusted_forwarded_address() {
        let proxies: TrustedProxies = "10.0.0.0/8, 192.0.2.1".parse().unwrap();
        let headers = forwarded_for(&["203.0.113.66, 198.51.100.7", "192.0.2.1"]);

        let client = proxies.resolve_client_ip(ip("10.0.0.2"), &headers);

        assert_eq!(client, ip("198.51.100.7"));
    }

    #[test]
    fn stops_at_malformed_forwarded_entries() {
        let proxies: TrustedProxies = "10.0.0.0/8".parse().unwrap();
        let headers = forwarded_for(&["198.51.100.7, not-an-address, 10.0.0.3"]);

        let client = proxies.resolve_client_ip(ip("10.0.0.2"), &headers);

        assert_eq!(client, ip("10.0.0.3"));
    }

    #[test]
    fn falls_back_to_trusted_peer_without_forwarded_header() {
        let proxies: TrustedProxies = "10.0.0.2".parse().unwrap();

        let client = proxies.resolve_client_ip(ip("10.0.0.2"), &HeaderMap::new());

        assert_eq!(client, ip("10.0.0.2"));
    }

    #[test]
    fn treats_ipv4_mapped_addresses_as_ipv4() {
        let proxies: TrustedProxies = "127.0.0.1".parse().unwrap();
        let headers = forwarded_for(&["::ffff:198.51.100.7"]);

        let client = proxies.resolve_client_ip(ip("::ffff:127.0.0.1"), &headers);

        assert_eq!(client, ip("198.51.100.7"));
    }

    #[test]
    fn rejects_invalid_proxy_entries() {
        assert!("10.0.0.0/8, proxy.local".parse::<TrustedProxies>().is_err());
        assert_eq!(
            " ".parse::<TrustedProxies>().unwrap(),
            TrustedProxies::default()
        );
    }
}
