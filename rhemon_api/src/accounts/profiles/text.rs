// SPDX-License-Identifier: AGPL-3.0-only

const INVISIBLE_CHARACTERS: &[char] = &[
    '\u{115F}', '\u{1160}', '\u{200B}', '\u{200C}', '\u{200D}', '\u{2060}', '\u{2800}', '\u{3164}',
    '\u{FEFF}', '\u{FFA0}',
];

pub(crate) fn is_spoofing_character(character: char) -> bool {
    matches!(character, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
        || matches!(character, '\u{2028}' | '\u{2029}')
}

pub(super) fn is_blank_character(character: char) -> bool {
    character.is_whitespace() || INVISIBLE_CHARACTERS.contains(&character)
}
