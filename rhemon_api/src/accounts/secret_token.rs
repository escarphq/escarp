// SPDX-License-Identifier: AGPL-3.0-only

use sha2::{Digest, Sha256};

const TOKEN_BYTES: usize = 32;
const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

pub(super) fn generate_secret_token() -> Result<String, getrandom::Error> {
    let mut bytes = [0_u8; TOKEN_BYTES];
    getrandom::fill(&mut bytes)?;
    let mut token = String::with_capacity(TOKEN_BYTES * 2);
    for byte in bytes {
        token.push(char::from(HEX_DIGITS[usize::from(byte >> 4)]));
        token.push(char::from(HEX_DIGITS[usize::from(byte & 0x0f)]));
    }
    Ok(token)
}

pub(super) fn is_well_formed_secret_token(input: &str) -> bool {
    input.len() == TOKEN_BYTES * 2 && input.bytes().all(|byte| HEX_DIGITS.contains(&byte))
}

pub(super) fn hash_secret_token(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_unique_hex_tokens() {
        let first = generate_secret_token().unwrap();
        let second = generate_secret_token().unwrap();

        assert_eq!(first.len(), TOKEN_BYTES * 2);
        assert!(is_well_formed_secret_token(&first));
        assert_ne!(first, second);
    }

    #[test]
    fn hashes_tokens_deterministically() {
        let token = generate_secret_token().unwrap();

        let hash = hash_secret_token(&token);

        assert_ne!(hash.as_slice(), token.as_bytes());
        assert_eq!(hash, hash_secret_token(&token));
    }

    #[test]
    fn recognizes_only_well_formed_tokens() {
        let token = "0a".repeat(TOKEN_BYTES);

        assert!(is_well_formed_secret_token(&token));
        for malformed in [
            "",
            "abc",
            &token.to_uppercase(),
            &format!("{token}0"),
            &"g".repeat(TOKEN_BYTES * 2),
            &"é".repeat(TOKEN_BYTES),
        ] {
            assert!(!is_well_formed_secret_token(malformed), "{malformed}");
        }
    }
}
