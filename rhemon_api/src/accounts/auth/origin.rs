// SPDX-License-Identifier: AGPL-3.0-only

use axum::http::{HeaderMap, HeaderName, Uri, header::ORIGIN};

const SEC_FETCH_SITE: HeaderName = HeaderName::from_static("sec-fetch-site");

#[derive(Clone)]
pub(crate) struct AllowedOrigin(Option<String>);

impl AllowedOrigin {
    pub(crate) fn of_url(url: &str) -> Self {
        Self(web_origin(url))
    }

    pub(crate) fn permits(&self, headers: &HeaderMap) -> bool {
        match headers.get(ORIGIN) {
            Some(origin) => origin
                .to_str()
                .ok()
                .and_then(web_origin)
                .is_some_and(|origin| self.0.as_deref() == Some(origin.as_str())),
            None => headers
                .get(SEC_FETCH_SITE)
                .is_none_or(|site| matches!(site.as_bytes(), b"same-origin" | b"none")),
        }
    }
}

fn web_origin(value: &str) -> Option<String> {
    let uri: Uri = value.parse().ok()?;
    let scheme = uri.scheme_str()?.to_ascii_lowercase();
    let default_port = match scheme.as_str() {
        "http" => 80,
        "https" => 443,
        _ => return None,
    };
    let host = uri.host().filter(|host| !host.is_empty())?;
    let host = host.to_ascii_lowercase();
    Some(match uri.port_u16() {
        Some(port) if port != default_port => format!("{scheme}://{host}:{port}"),
        _ => format!("{scheme}://{host}"),
    })
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    fn headers(values: &[(&str, &str)]) -> HeaderMap {
        values
            .iter()
            .map(|(name, value)| {
                (
                    HeaderName::from_bytes(name.as_bytes()).unwrap(),
                    HeaderValue::from_str(value).unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn normalizes_web_origins() {
        assert_eq!(
            web_origin("HTTPS://Rhemon.Example:443/wiki").as_deref(),
            Some("https://rhemon.example")
        );
        assert_eq!(
            web_origin("http://localhost:3000").as_deref(),
            Some("http://localhost:3000")
        );
        assert_eq!(
            web_origin("http://[::1]:5173").as_deref(),
            Some("http://[::1]:5173")
        );
        assert_eq!(web_origin("null"), None);
        assert_eq!(web_origin("ftp://rhemon.example"), None);
        assert_eq!(web_origin("/login"), None);
    }

    #[test]
    fn permits_only_the_configured_origin() {
        let allowed = AllowedOrigin::of_url("https://rhemon.example/wiki");

        assert!(allowed.permits(&headers(&[("origin", "https://rhemon.example")])));
        assert!(allowed.permits(&headers(&[("origin", "https://RHEMON.example:443")])));
        for origin in [
            "https://evil.example",
            "http://rhemon.example",
            "https://rhemon.example:8443",
            "https://sub.rhemon.example",
            "null",
            "",
        ] {
            assert!(
                !allowed.permits(&headers(&[("origin", origin)])),
                "{origin}"
            );
        }
    }

    #[test]
    fn permits_requests_without_origin_unless_marked_cross_origin() {
        let allowed = AllowedOrigin::of_url("https://rhemon.example");

        assert!(allowed.permits(&HeaderMap::new()));
        assert!(allowed.permits(&headers(&[("sec-fetch-site", "same-origin")])));
        assert!(allowed.permits(&headers(&[("sec-fetch-site", "none")])));
        assert!(!allowed.permits(&headers(&[("sec-fetch-site", "same-site")])));
        assert!(!allowed.permits(&headers(&[("sec-fetch-site", "cross-site")])));
    }

    #[test]
    fn rejects_every_origin_without_a_valid_configured_url() {
        let allowed = AllowedOrigin::of_url("not a url");

        assert!(!allowed.permits(&headers(&[("origin", "https://rhemon.example")])));
    }
}
