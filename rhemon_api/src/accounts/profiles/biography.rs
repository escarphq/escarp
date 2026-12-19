// SPDX-License-Identifier: AGPL-3.0-only

use unicode_segmentation::UnicodeSegmentation;

use super::text::{is_blank_character, is_spoofing_character};

const MAX_BIOGRAPHY_GRAPHEMES: usize = 500;
const MAX_BIOGRAPHY_CHARACTERS: usize = 2000;
const MAX_BIOGRAPHY_LINES: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Biography(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BiographyError {
    #[error("biography must not be longer than 500 characters")]
    TooLong,
    #[error("biography must not have more than 10 lines")]
    TooManyLines,
    #[error("biography contains a disallowed character")]
    DisallowedCharacter,
}

impl Biography {
    pub fn parse(input: &str) -> Result<Self, BiographyError> {
        let normalized = input.replace("\r\n", "\n");
        let biography = normalized.trim();

        if biography.chars().any(is_disallowed_character) {
            return Err(BiographyError::DisallowedCharacter);
        }
        if biography.chars().all(is_blank_character) {
            return Ok(Self(String::new()));
        }
        if biography.graphemes(true).count() > MAX_BIOGRAPHY_GRAPHEMES
            || biography.chars().count() > MAX_BIOGRAPHY_CHARACTERS
        {
            return Err(BiographyError::TooLong);
        }
        if biography.lines().count() > MAX_BIOGRAPHY_LINES {
            return Err(BiographyError::TooManyLines);
        }

        Ok(Self(biography.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_disallowed_character(character: char) -> bool {
    (character.is_control() && character != '\n') || is_spoofing_character(character)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_line_breaks_and_unicode() {
        let input = "Historian of 山田 maps 🗺️\nBased in Lisbon.";

        assert_eq!(Biography::parse(input).unwrap().as_str(), input);
    }

    #[test]
    fn normalizes_windows_line_breaks_and_trims() {
        assert_eq!(
            Biography::parse("  First\r\nSecond \n ").unwrap().as_str(),
            "First\nSecond"
        );
    }

    #[test]
    fn treats_blank_input_as_empty() {
        for input in ["", "   ", "\n\n", "\u{200B}\u{3164}"] {
            assert_eq!(Biography::parse(input).unwrap().as_str(), "");
        }
    }

    #[test]
    fn rejects_control_and_spoofing_characters() {
        for input in [
            "Tab\there",
            "Null\u{0000}",
            "Bidi\u{202E}",
            "Sep\u{2028}x",
            "CR\ronly",
        ] {
            assert_eq!(
                Biography::parse(input),
                Err(BiographyError::DisallowedCharacter)
            );
        }
    }

    #[test]
    fn enforces_length_and_line_limits() {
        assert!(Biography::parse(&"a".repeat(500)).is_ok());
        assert_eq!(
            Biography::parse(&"a".repeat(501)),
            Err(BiographyError::TooLong)
        );
        assert!(Biography::parse(&"👨‍👩‍👧‍👦".repeat(200)).is_ok());
        assert_eq!(
            Biography::parse(&"e\u{0301}\u{0301}\u{0301}\u{0301}".repeat(500)),
            Err(BiographyError::TooLong)
        );
        assert!(Biography::parse(&["line"; 10].join("\n")).is_ok());
        assert_eq!(
            Biography::parse(&["line"; 11].join("\n")),
            Err(BiographyError::TooManyLines)
        );
    }
}
