// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt;

use sha2::{Digest, Sha256};

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const PREFIX: &str = "RHMN";
const CODE_LENGTH: usize = 20;
const GROUP_LENGTH: usize = 5;
const MAX_INPUT_BYTES: usize = 64;

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct InvitationCode(String);

impl InvitationCode {
    pub(crate) fn generate() -> Result<Self, getrandom::Error> {
        let mut bytes = [0_u8; CODE_LENGTH];
        getrandom::fill(&mut bytes)?;
        Ok(Self(
            bytes
                .into_iter()
                .map(|byte| char::from(ALPHABET[usize::from(byte) % ALPHABET.len()]))
                .collect(),
        ))
    }

    pub(crate) fn parse(input: &str) -> Option<Self> {
        if input.len() > MAX_INPUT_BYTES {
            return None;
        }
        let symbols: String = input
            .chars()
            .filter(|character| !character.is_whitespace() && *character != '-')
            .map(normalize_symbol)
            .collect::<Option<_>>()?;
        let code = if symbols.len() == PREFIX.len() + CODE_LENGTH {
            symbols.strip_prefix(PREFIX)?
        } else {
            &symbols
        };
        (code.len() == CODE_LENGTH).then(|| Self(code.to_owned()))
    }

    pub(crate) fn hash(&self) -> [u8; 32] {
        Sha256::digest(self.0.as_bytes()).into()
    }

    pub(crate) fn reveal(&self) -> String {
        let mut formatted = String::from(PREFIX);
        for (position, symbol) in self.0.chars().enumerate() {
            if position % GROUP_LENGTH == 0 {
                formatted.push('-');
            }
            formatted.push(symbol);
        }
        formatted
    }
}

impl fmt::Debug for InvitationCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("InvitationCode(redacted)")
    }
}

fn normalize_symbol(character: char) -> Option<char> {
    let symbol = match character.to_ascii_uppercase() {
        'O' => '0',
        'I' | 'L' => '1',
        other => other,
    };
    u8::try_from(symbol)
        .is_ok_and(|byte| ALPHABET.contains(&byte))
        .then_some(symbol)
}

#[cfg(test)]
mod tests {
    use super::*;

    const REVEALED: &str = "RHMN-0123A-BCDEF-GHJKM-NPQRS";

    #[test]
    fn generated_codes_are_unique_and_round_trip() {
        let first = InvitationCode::generate().unwrap();
        let second = InvitationCode::generate().unwrap();

        assert_ne!(first, second);
        assert_eq!(InvitationCode::parse(&first.reveal()), Some(first));
    }

    #[test]
    fn accepts_the_ways_people_type_a_code() {
        let code = InvitationCode::parse(REVEALED).unwrap();

        assert_eq!(code.reveal(), REVEALED);
        for input in [
            "rhmn-0123a-bcdef-ghjkm-npqrs",
            "0123A-BCDEF-GHJKM-NPQRS",
            " RHMN 0123A BCDEF GHJKM NPQRS\n",
            "RHMN0123ABCDEFGHJKMNPQRS",
            "RHMN-O123A-BCDEF-GHJKM-NPQRS",
            "RHMN-0i23A-BCDEF-GHJKM-NPQRS",
            "RHMN-0L23A-BCDEF-GHJKM-NPQRS",
        ] {
            assert_eq!(
                InvitationCode::parse(input).as_ref(),
                Some(&code),
                "{input}"
            );
        }
    }

    #[test]
    fn rejects_malformed_codes() {
        for input in [
            "",
            "RHMN",
            "RHMN-0123A-BCDEF-GHJKM-NPQR",
            "RHMN-0123A-BCDEF-GHJKM-NPQRST",
            "ABCD-0123A-BCDEF-GHJKM-NPQRS",
            "RHMN-0123U-BCDEF-GHJKM-NPQRS",
            "RHMN-0123é-BCDEF-GHJKM-NPQRS",
            &" ".repeat(100),
        ] {
            assert_eq!(InvitationCode::parse(input), None, "{input}");
        }
    }

    #[test]
    fn hides_the_code_in_debug_output() {
        let code = InvitationCode::parse(REVEALED).unwrap();

        assert_eq!(format!("{code:?}"), "InvitationCode(redacted)");
        assert_ne!(code.hash().as_slice(), code.reveal().as_bytes());
    }
}
