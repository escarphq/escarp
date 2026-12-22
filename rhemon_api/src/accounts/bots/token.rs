// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt;

use crate::accounts::secret_token::{
    generate_secret_token, hash_secret_token, is_well_formed_secret_token,
};

const TOKEN_PREFIX: &str = "rbt_";
const SECRET_LENGTH: usize = 64;
const CHECKSUM_LENGTH: usize = 8;
const TOKEN_LENGTH: usize = TOKEN_PREFIX.len() + SECRET_LENGTH + CHECKSUM_LENGTH;
const VISIBLE_SUFFIX_LENGTH: usize = 4;

pub(crate) struct BotTokenSecret(String);

impl BotTokenSecret {
    pub(super) fn generate() -> Result<Self, getrandom::Error> {
        let secret = generate_secret_token()?;
        let body = format!("{TOKEN_PREFIX}{secret}");
        let checksum = checksum(&body);
        Ok(Self(format!("{body}{checksum}")))
    }

    pub(super) fn hash(&self) -> [u8; 32] {
        hash_secret_token(&self.0)
    }

    pub(super) fn last_four(&self) -> &str {
        &self.0[TOKEN_LENGTH - VISIBLE_SUFFIX_LENGTH..]
    }

    pub(super) fn into_string(self) -> String {
        self.0
    }
}

impl fmt::Debug for BotTokenSecret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("BotTokenSecret(<redacted>)")
    }
}

pub(super) fn hash_presented_token(presented: &str) -> Option<[u8; 32]> {
    if presented.len() != TOKEN_LENGTH || !presented.is_ascii() {
        return None;
    }
    let (body, presented_checksum) = presented.split_at(TOKEN_LENGTH - CHECKSUM_LENGTH);
    let secret = body.strip_prefix(TOKEN_PREFIX)?;
    if !is_well_formed_secret_token(secret) || checksum(body) != presented_checksum {
        return None;
    }
    Some(hash_secret_token(presented))
}

fn checksum(body: &str) -> String {
    format!("{:08x}", crc32fast::hash(body.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_prefixed_tokens_with_a_valid_checksum() {
        let token = BotTokenSecret::generate().unwrap();
        let hash = token.hash();
        let text = token.into_string();

        assert_eq!(text.len(), TOKEN_LENGTH);
        assert!(text.starts_with("rbt_"));
        assert_eq!(
            checksum(&text[..TOKEN_LENGTH - CHECKSUM_LENGTH]),
            text[TOKEN_LENGTH - CHECKSUM_LENGTH..]
        );
        assert_eq!(hash, hash_secret_token(&text));
    }

    #[test]
    fn exposes_only_the_last_four_characters() {
        let token = BotTokenSecret::generate().unwrap();
        let last_four = token.last_four().to_owned();
        let text = token.into_string();

        assert_eq!(last_four.len(), 4);
        assert!(text.ends_with(&last_four));
    }

    #[test]
    fn hashes_only_well_formed_presented_tokens() {
        let token = BotTokenSecret::generate().unwrap();
        let hash = token.hash();
        let text = token.into_string();

        assert_eq!(hash_presented_token(&text), Some(hash));
        let mut altered = text.clone().into_bytes();
        altered[10] = if altered[10] == b'a' { b'b' } else { b'a' };
        let altered = String::from_utf8(altered).unwrap();
        assert_eq!(hash_presented_token(&altered), None);
        assert_eq!(hash_presented_token(&text.to_uppercase()), None);
        assert_eq!(hash_presented_token(&text[..TOKEN_LENGTH - 1]), None);
        assert_eq!(
            hash_presented_token(&text.replacen("rbt_", "rbx_", 1)),
            None
        );
        assert_eq!(hash_presented_token(&format!("{text} ")), None);
        assert_eq!(hash_presented_token(""), None);
    }

    #[test]
    fn redacts_the_secret_in_debug_output() {
        let token = BotTokenSecret::generate().unwrap();
        let debug = format!("{token:?}");

        assert!(!debug.contains(&token.into_string()[4..]));
    }
}
