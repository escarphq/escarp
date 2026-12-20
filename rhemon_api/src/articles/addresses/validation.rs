// SPDX-License-Identifier: AGPL-3.0-only

use crate::accounts::{is_blank_character, is_spoofing_character};

const MAX_REASON_LENGTH: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddressChangeReason(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AddressChangeReasonError {
    #[error("reason must be between 1 and 200 characters long")]
    InvalidLength,
    #[error("reason contains a disallowed character")]
    DisallowedCharacter,
}

impl AddressChangeReason {
    pub fn parse(input: &str) -> Result<Self, AddressChangeReasonError> {
        let reason = input.trim();
        if reason
            .chars()
            .any(|character| character.is_control() || is_spoofing_character(character))
        {
            return Err(AddressChangeReasonError::DisallowedCharacter);
        }
        if reason.chars().all(is_blank_character) || reason.chars().count() > MAX_REASON_LENGTH {
            return Err(AddressChangeReasonError::InvalidLength);
        }
        Ok(Self(reason.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_reasons_and_limits_their_length_in_characters() {
        assert_eq!(
            AddressChangeReason::parse("  Fix typo ").unwrap().as_str(),
            "Fix typo"
        );
        assert!(AddressChangeReason::parse(&"é".repeat(200)).is_ok());
        for input in [
            "",
            "   ",
            "\n",
            "\u{200B}",
            "\u{3164} \u{2800}",
            &"é".repeat(201),
        ] {
            assert_eq!(
                AddressChangeReason::parse(input),
                Err(AddressChangeReasonError::InvalidLength)
            );
        }
    }

    #[test]
    fn rejects_control_and_spoofing_characters_in_reasons() {
        for input in [
            "Fix\ntypo",
            "Fix\u{0000}typo",
            "Fix\u{2028}typo",
            "Fix\u{202E}typo",
        ] {
            assert_eq!(
                AddressChangeReason::parse(input),
                Err(AddressChangeReasonError::DisallowedCharacter)
            );
        }
    }
}
