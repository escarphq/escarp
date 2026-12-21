// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt;

use aes_gcm::{
    Aes256Gcm, Key, KeyInit,
    aead::{Aead, Nonce, Payload},
};
use uuid::Uuid;

const KEY_VERSION: u8 = 1;
const KEY_BYTES: usize = 32;
const NONCE_BYTES: usize = 12;
const TAG_BYTES: usize = 16;
const HEADER_BYTES: usize = 1 + NONCE_BYTES;

#[derive(Clone)]
pub struct ReportEncryptionKey {
    bytes: [u8; KEY_BYTES],
    cipher: Aes256Gcm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ReportEncryptionKeyError {
    #[error("must be {} hexadecimal characters", KEY_BYTES * 2)]
    InvalidFormat,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum SealError {
    #[error("the operating system provided no random bytes")]
    Random(#[source] getrandom::Error),
    #[error("the value could not be encrypted")]
    Encrypt,
    #[error("the sealed value is malformed or was sealed with another key")]
    Open,
}

impl ReportEncryptionKey {
    pub fn from_hex(input: &str) -> Result<Self, ReportEncryptionKeyError> {
        let digits = input.as_bytes();
        if digits.len() != KEY_BYTES * 2 {
            return Err(ReportEncryptionKeyError::InvalidFormat);
        }
        let bytes = digits
            .chunks_exact(2)
            .map(|pair| match pair {
                [high, low] => Ok(hex_value(*high)? << 4 | hex_value(*low)?),
                _ => Err(ReportEncryptionKeyError::InvalidFormat),
            })
            .collect::<Result<Vec<u8>, _>>()?;
        let bytes = <[u8; KEY_BYTES]>::try_from(bytes)
            .map_err(|_| ReportEncryptionKeyError::InvalidFormat)?;
        Ok(Self::from_bytes(bytes))
    }

    fn from_bytes(bytes: [u8; KEY_BYTES]) -> Self {
        Self {
            cipher: Aes256Gcm::new(&Key::<Aes256Gcm>::from(bytes)),
            bytes,
        }
    }

    pub(crate) fn seal(
        &self,
        case_id: Uuid,
        field: &str,
        plaintext: &str,
    ) -> Result<Vec<u8>, SealError> {
        let mut nonce_bytes = [0_u8; NONCE_BYTES];
        getrandom::fill(&mut nonce_bytes).map_err(SealError::Random)?;
        let aad = associated_data(case_id, field);
        let ciphertext = self
            .cipher
            .encrypt(
                &Nonce::<Aes256Gcm>::from(nonce_bytes),
                Payload {
                    msg: plaintext.as_bytes(),
                    aad: &aad,
                },
            )
            .map_err(|_| SealError::Encrypt)?;
        let mut sealed = Vec::with_capacity(HEADER_BYTES + ciphertext.len());
        sealed.push(KEY_VERSION);
        sealed.extend_from_slice(&nonce_bytes);
        sealed.extend_from_slice(&ciphertext);
        Ok(sealed)
    }

    pub(crate) fn open(
        &self,
        case_id: Uuid,
        field: &str,
        sealed: &[u8],
    ) -> Result<String, SealError> {
        let (&version, rest) = sealed.split_first().ok_or(SealError::Open)?;
        if version != KEY_VERSION || rest.len() < NONCE_BYTES + TAG_BYTES {
            return Err(SealError::Open);
        }
        let (nonce_bytes, ciphertext) = rest.split_at(NONCE_BYTES);
        let nonce_bytes: [u8; NONCE_BYTES] = nonce_bytes.try_into().map_err(|_| SealError::Open)?;
        let aad = associated_data(case_id, field);
        let plaintext = self
            .cipher
            .decrypt(
                &Nonce::<Aes256Gcm>::from(nonce_bytes),
                Payload {
                    msg: ciphertext,
                    aad: &aad,
                },
            )
            .map_err(|_| SealError::Open)?;
        String::from_utf8(plaintext).map_err(|_| SealError::Open)
    }
}

fn associated_data(case_id: Uuid, field: &str) -> Vec<u8> {
    let mut aad = Vec::with_capacity(1 + 16 + field.len());
    aad.push(KEY_VERSION);
    aad.extend_from_slice(case_id.as_bytes());
    aad.extend_from_slice(field.as_bytes());
    aad
}

fn hex_value(digit: u8) -> Result<u8, ReportEncryptionKeyError> {
    char::from(digit)
        .to_digit(16)
        .and_then(|value| u8::try_from(value).ok())
        .ok_or(ReportEncryptionKeyError::InvalidFormat)
}

impl PartialEq for ReportEncryptionKey {
    fn eq(&self, other: &Self) -> bool {
        self.bytes == other.bytes
    }
}

impl Eq for ReportEncryptionKey {}

impl fmt::Debug for ReportEncryptionKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ReportEncryptionKey(<redacted>)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

    fn key() -> ReportEncryptionKey {
        ReportEncryptionKey::from_hex(KEY).unwrap()
    }

    #[test]
    fn round_trips_and_does_not_contain_plaintext() {
        let case = Uuid::now_v7();
        let sealed = key().seal(case, "description", "private text").unwrap();

        assert_eq!(sealed[0], KEY_VERSION);
        assert!(!sealed.windows(7).any(|window| window == b"private"));
        assert_eq!(
            key().open(case, "description", &sealed).unwrap(),
            "private text"
        );
    }

    #[test]
    fn uses_a_fresh_nonce_per_value() {
        let case = Uuid::now_v7();

        assert_ne!(
            key().seal(case, "description", "same").unwrap(),
            key().seal(case, "description", "same").unwrap()
        );
    }

    #[test]
    fn rejects_other_keys_cases_fields_and_tampering() {
        let case = Uuid::now_v7();
        let sealed = key().seal(case, "description", "text").unwrap();
        let other = ReportEncryptionKey::from_hex(&"ab".repeat(32)).unwrap();

        assert!(other.open(case, "description", &sealed).is_err());
        assert!(key().open(Uuid::now_v7(), "description", &sealed).is_err());
        assert!(key().open(case, "target_url", &sealed).is_err());
        let mut tampered = sealed.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert!(key().open(case, "description", &tampered).is_err());
        let mut other_version = sealed;
        other_version[0] = 2;
        assert!(key().open(case, "description", &other_version).is_err());
        assert!(key().open(case, "description", &[]).is_err());
    }

    #[test]
    fn parses_only_exact_hexadecimal_keys() {
        assert!(ReportEncryptionKey::from_hex(KEY).is_ok());
        assert!(ReportEncryptionKey::from_hex(&KEY[2..]).is_err());
        assert!(ReportEncryptionKey::from_hex(&format!("{KEY}00")).is_err());
        assert!(ReportEncryptionKey::from_hex(&"zz".repeat(32)).is_err());
    }

    #[test]
    fn debug_output_is_redacted() {
        assert_eq!(format!("{:?}", key()), "ReportEncryptionKey(<redacted>)");
    }
}
