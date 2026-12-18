// SPDX-License-Identifier: AGPL-3.0-only

use unicode_segmentation::UnicodeSegmentation;

const MAX_DISPLAY_NAME_GRAPHEMES: usize = 64;

const INVISIBLE_CHARACTERS: &[char] = &[
    '\u{115F}', '\u{1160}', '\u{200B}', '\u{200C}', '\u{200D}', '\u{2060}', '\u{2800}', '\u{3164}',
    '\u{FEFF}', '\u{FFA0}',
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayName(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DisplayNameError {
    #[error("display name must not be blank")]
    Blank,
    #[error("display name must not be longer than 64 characters")]
    TooLong,
    #[error("display name contains a disallowed character")]
    DisallowedCharacter,
}

impl DisplayName {
    pub fn parse(input: &str) -> Result<Self, DisplayNameError> {
        let display_name = input.trim();

        if display_name.chars().any(is_disallowed_character) {
            return Err(DisplayNameError::DisallowedCharacter);
        }
        if display_name.chars().all(is_blank_character) {
            return Err(DisplayNameError::Blank);
        }
        if display_name.graphemes(true).count() > MAX_DISPLAY_NAME_GRAPHEMES {
            return Err(DisplayNameError::TooLong);
        }

        Ok(Self(display_name.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_disallowed_character(character: char) -> bool {
    character.is_control()
        || matches!(character, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
        || matches!(character, '\u{2028}' | '\u{2029}')
}

fn is_blank_character(character: char) -> bool {
    character.is_whitespace() || INVISIBLE_CHARACTERS.contains(&character)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_unicode_and_emoji() {
        for input in [
            "Jane Doe",
            "Zoë",
            "山田太郎",
            "محمد",
            "Ἀριστοτέλης",
            "🦊",
            "👩‍🔬 Marie",
        ] {
            assert_eq!(DisplayName::parse(input).unwrap().as_str(), input);
        }
    }

    #[test]
    fn trims_surrounding_whitespace() {
        assert_eq!(DisplayName::parse("  Jane  ").unwrap().as_str(), "Jane");
    }

    #[test]
    fn counts_grapheme_clusters() {
        let family = "👨‍👩‍👧‍👦";
        assert!(DisplayName::parse(&family.repeat(64)).is_ok());
        assert_eq!(
            DisplayName::parse(&family.repeat(65)),
            Err(DisplayNameError::TooLong)
        );
        assert!(DisplayName::parse(&"é".repeat(64)).is_ok());
    }

    #[test]
    fn rejects_blank_names() {
        for input in [
            "",
            "   ",
            "\u{3000}",
            "\u{200B}\u{200B}",
            "\u{3164}",
            " \u{2800} ",
        ] {
            assert_eq!(DisplayName::parse(input), Err(DisplayNameError::Blank));
        }
    }

    #[test]
    fn rejects_control_characters() {
        for input in [
            "Jane\u{0000}",
            "Jane\nDoe",
            "Jane\tDoe",
            "Jane\u{007F}",
            "Jane\u{009B}",
        ] {
            assert_eq!(
                DisplayName::parse(input),
                Err(DisplayNameError::DisallowedCharacter)
            );
        }
    }

    #[test]
    fn rejects_bidirectional_overrides_and_line_separators() {
        for input in ["Jane\u{202E}eoD", "Jane\u{2066}Doe", "Jane\u{2028}Doe"] {
            assert_eq!(
                DisplayName::parse(input),
                Err(DisplayNameError::DisallowedCharacter)
            );
        }
    }
}
