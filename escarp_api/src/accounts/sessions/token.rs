// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt;

use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};

const TOKEN_BYTES: usize = 32;
const CSRF_TOKEN_BYTES: usize = 32;
const CSRF_CONTEXT: &[u8] = b"escarp.session.csrf";
const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

pub(crate) struct SessionToken(String);

impl SessionToken {
    pub(super) fn generate() -> Result<Self, getrandom::Error> {
        let mut bytes = [0_u8; TOKEN_BYTES];
        getrandom::fill(&mut bytes)?;
        Ok(Self(encode_hex(&bytes)))
    }

    pub(super) fn parse(input: &str) -> Option<Self> {
        let valid = input.len() == TOKEN_BYTES * 2 && decode_hex(input).is_some();
        valid.then(|| Self(input.to_owned()))
    }

    pub(super) fn as_str(&self) -> &str {
        &self.0
    }

    pub(super) fn hash(&self) -> [u8; 32] {
        Sha256::digest(self.0.as_bytes()).into()
    }

    pub(crate) fn csrf_token(&self) -> String {
        encode_hex(&self.csrf_mac().finalize().into_bytes())
    }

    pub(super) fn verify_csrf_token(&self, candidate: &str) -> bool {
        decode_hex(candidate)
            .filter(|bytes| bytes.len() == CSRF_TOKEN_BYTES)
            .is_some_and(|bytes| self.csrf_mac().verify_slice(&bytes).is_ok())
    }

    fn csrf_mac(&self) -> Hmac<Sha256> {
        let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(self.0.as_bytes())
            .unwrap_or_else(|_| unreachable!("HMAC accepts keys of any length"));
        mac.update(CSRF_CONTEXT);
        mac
    }
}

impl fmt::Debug for SessionToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SessionToken(<redacted>)")
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        encoded.push(char::from(HEX_DIGITS[usize::from(byte >> 4)]));
        encoded.push(char::from(HEX_DIGITS[usize::from(byte & 0x0f)]));
    }
    encoded
}

fn decode_hex(input: &str) -> Option<Vec<u8>> {
    let digits = input.as_bytes();
    if !digits.len().is_multiple_of(2) {
        return None;
    }
    digits
        .chunks_exact(2)
        .map(|pair| Some(hex_value(pair[0])? << 4 | hex_value(pair[1])?))
        .collect()
}

fn hex_value(digit: u8) -> Option<u8> {
    HEX_DIGITS
        .iter()
        .position(|candidate| *candidate == digit)
        .and_then(|value| u8::try_from(value).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_unique_lowercase_hex_tokens() {
        let first = SessionToken::generate().unwrap();
        let second = SessionToken::generate().unwrap();

        assert_eq!(first.as_str().len(), 64);
        assert!(SessionToken::parse(first.as_str()).is_some());
        assert_ne!(first.as_str(), second.as_str());
    }

    #[test]
    fn rejects_malformed_tokens() {
        assert!(SessionToken::parse(&"a".repeat(63)).is_none());
        assert!(SessionToken::parse(&"a".repeat(65)).is_none());
        assert!(SessionToken::parse(&"A".repeat(64)).is_none());
        assert!(SessionToken::parse(&"g".repeat(64)).is_none());
        assert!(SessionToken::parse(&"é".repeat(32)).is_none());
    }

    #[test]
    fn hashes_tokens_with_sha256() {
        let token = SessionToken::parse(&"0".repeat(64)).unwrap();

        assert_eq!(
            token.hash(),
            <[u8; 32]>::from(Sha256::digest("0".repeat(64)))
        );
    }

    #[test]
    fn binds_csrf_tokens_to_the_session() {
        let token = SessionToken::generate().unwrap();
        let other = SessionToken::generate().unwrap();
        let csrf_token = token.csrf_token();

        assert_eq!(csrf_token.len(), 64);
        assert!(token.verify_csrf_token(&csrf_token));
        assert!(!other.verify_csrf_token(&csrf_token));
        assert!(!token.verify_csrf_token(&csrf_token[..62]));
        assert!(!token.verify_csrf_token(""));
        assert!(!token.verify_csrf_token(token.as_str()));
    }

    #[test]
    fn redacts_debug_output() {
        let token = SessionToken::generate().unwrap();

        assert_eq!(format!("{token:?}"), "SessionToken(<redacted>)");
    }
}
