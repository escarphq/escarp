// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use axum::http::{HeaderMap, HeaderValue, header::COOKIE};

use super::token::SessionToken;

const SECURE_COOKIE_NAME: &str = "__Host-escarp_session";
const INSECURE_COOKIE_NAME: &str = "escarp_session";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SessionCookie {
    secure: bool,
}

impl SessionCookie {
    pub(crate) fn new(secure: bool) -> Self {
        Self { secure }
    }

    fn name(self) -> &'static str {
        if self.secure {
            SECURE_COOKIE_NAME
        } else {
            INSECURE_COOKIE_NAME
        }
    }

    pub(crate) fn read(self, headers: &HeaderMap) -> Option<SessionToken> {
        headers
            .get_all(COOKIE)
            .iter()
            .flat_map(|value| value.as_bytes().split(|byte| *byte == b';'))
            .filter_map(|pair| std::str::from_utf8(pair.trim_ascii()).ok())
            .filter_map(|pair| pair.split_once('='))
            .filter(|(name, _)| *name == self.name())
            .find_map(|(_, value)| SessionToken::parse(value))
    }

    pub(crate) fn issue(self, token: &SessionToken, max_age: Duration) -> HeaderValue {
        self.header(token.as_str(), max_age.as_secs())
    }

    pub(crate) fn clear(self) -> HeaderValue {
        self.header("", 0)
    }

    fn header(self, value: &str, max_age_seconds: u64) -> HeaderValue {
        let secure = if self.secure { "; Secure" } else { "" };
        let cookie = format!(
            "{}={value}; Path=/; Max-Age={max_age_seconds}; HttpOnly; SameSite=Lax{secure}",
            self.name()
        );
        HeaderValue::try_from(cookie)
            .unwrap_or_else(|_| unreachable!("session cookies contain only visible ASCII"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token() -> SessionToken {
        SessionToken::parse(&"ab".repeat(32)).unwrap()
    }

    fn cookie_headers(values: &[&str]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for value in values {
            headers.append(COOKIE, HeaderValue::from_str(value).unwrap());
        }
        headers
    }

    #[test]
    fn issues_host_only_secure_cookies() {
        let header = SessionCookie::new(true).issue(&token(), Duration::from_secs(60));

        assert_eq!(
            header,
            format!(
                "__Host-escarp_session={}; Path=/; Max-Age=60; HttpOnly; SameSite=Lax; Secure",
                "ab".repeat(32)
            )
        );
    }

    #[test]
    fn omits_secure_attribute_when_disabled() {
        let header = SessionCookie::new(false).issue(&token(), Duration::from_secs(60));

        assert!(header.to_str().unwrap().starts_with("escarp_session="));
        assert!(!header.to_str().unwrap().contains("Secure"));
        assert!(header.to_str().unwrap().contains("HttpOnly"));
    }

    #[test]
    fn clears_the_cookie() {
        let header = SessionCookie::new(true).clear();

        assert_eq!(
            header,
            "__Host-escarp_session=; Path=/; Max-Age=0; HttpOnly; SameSite=Lax; Secure"
        );
    }

    #[test]
    fn reads_the_session_token_among_other_cookies() {
        let cookie = SessionCookie::new(true);
        let headers = cookie_headers(&[
            "theme=dark",
            &format!("lang=en; __Host-escarp_session={}", "ab".repeat(32)),
        ]);

        assert_eq!(cookie.read(&headers).unwrap().as_str(), "ab".repeat(32));
    }

    #[test]
    fn reads_the_session_token_next_to_non_ascii_cookies() {
        let cookie = SessionCookie::new(true);
        let mut value = b"note=caf\xe9; __Host-escarp_session=".to_vec();
        value.extend_from_slice("ab".repeat(32).as_bytes());
        let mut headers = HeaderMap::new();
        headers.append(COOKIE, HeaderValue::from_bytes(&value).unwrap());

        assert_eq!(cookie.read(&headers).unwrap().as_str(), "ab".repeat(32));
    }

    #[test]
    fn ignores_malformed_and_foreign_cookies() {
        let cookie = SessionCookie::new(true);
        let insecure_name = cookie_headers(&[&format!("escarp_session={}", "ab".repeat(32))]);
        let malformed = cookie_headers(&["__Host-escarp_session=not-a-token"]);

        assert!(cookie.read(&insecure_name).is_none());
        assert!(cookie.read(&malformed).is_none());
        assert!(cookie.read(&HeaderMap::new()).is_none());
    }
}
