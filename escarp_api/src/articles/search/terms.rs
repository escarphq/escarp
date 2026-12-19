// SPDX-License-Identifier: AGPL-3.0-only

use std::ops::Range;

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

const MAX_TERM_CHARACTERS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TokenKind {
    Word,
    Pair,
    PairEnd,
    Single,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Token {
    pub(super) range: Range<usize>,
    pub(super) term: String,
    pub(super) kind: TokenKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Script {
    Spaced,
    Unspaced,
}

struct Segment {
    range: Range<usize>,
    script: Script,
}

pub(super) fn tokenize(text: &str) -> impl Iterator<Item = Token> {
    segments(text).flat_map(move |segment| match segment.script {
        Script::Spaced => word_token(text, segment.range).into_iter().collect(),
        Script::Unspaced => pair_tokens(text, segment.range),
    })
}

pub(super) fn title_key(text: &str) -> String {
    let words: Vec<String> = segments(text)
        .map(|segment| fold_term(&text[segment.range]))
        .filter(|word| !word.is_empty())
        .collect();
    words.join(" ")
}

pub(super) fn title_text(text: &str) -> String {
    let folded: String = text
        .chars()
        .filter(|&character| !is_ignorable(character))
        .nfkc()
        .flat_map(fold_case)
        .nfc()
        .collect();
    folded
        .split(|character: char| character.is_whitespace() || character.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn segments(text: &str) -> impl Iterator<Item = Segment> {
    let mut characters = text.char_indices().peekable();
    std::iter::from_fn(move || {
        let (start, first) = characters.find(|(_, character)| character.is_alphanumeric())?;
        let script = script_of(first);
        let mut end = start + first.len_utf8();
        while let Some((index, character)) = characters.next_if(|&(_, character)| {
            extends_character(character)
                || (character.is_alphanumeric() && script_of(character) == script)
        }) {
            end = index + character.len_utf8();
        }
        Some(Segment {
            range: start..end,
            script,
        })
    })
}

fn word_token(text: &str, range: Range<usize>) -> Option<Token> {
    let term = fold_term(&text[range.clone()]);
    (!term.is_empty()).then_some(Token {
        range,
        term,
        kind: TokenKind::Word,
    })
}

fn pair_tokens(text: &str, range: Range<usize>) -> Vec<Token> {
    let mut characters: Vec<(Range<usize>, String)> = Vec::new();
    let mut starts = text[range.clone()]
        .char_indices()
        .filter(|&(_, character)| !extends_character(character))
        .map(|(index, _)| range.start + index)
        .peekable();
    while let Some(start) = starts.next() {
        let end = starts.peek().copied().unwrap_or(range.end);
        let term = fold_term(&text[start..end]);
        if !term.is_empty() {
            characters.push((start..end, term));
        }
    }

    let mut tokens: Vec<Token> = characters
        .windows(2)
        .map(|pair| Token {
            range: pair[0].0.start..pair[1].0.end,
            term: format!("{}{}", pair[0].1, pair[1].1),
            kind: TokenKind::Pair,
        })
        .collect();
    let kind = if tokens.is_empty() {
        TokenKind::Single
    } else {
        TokenKind::PairEnd
    };
    tokens.extend(
        characters
            .pop()
            .map(|(range, term)| Token { range, term, kind }),
    );
    tokens
}

fn fold_term(text: &str) -> String {
    if text.is_ascii() {
        return text
            .chars()
            .take(MAX_TERM_CHARACTERS)
            .map(|character| character.to_ascii_lowercase())
            .collect();
    }
    text.chars()
        .filter(|&character| !is_ignorable(character))
        .nfkd()
        .flat_map(fold_case)
        .filter(|&character| !is_optional_mark(character))
        .flat_map(expand_letter)
        .nfc()
        .filter(|&character| character.is_alphanumeric() || is_combining_mark(character))
        .take(MAX_TERM_CHARACTERS)
        .collect()
}

fn fold_case(character: char) -> impl Iterator<Item = char> {
    character.to_uppercase().flat_map(char::to_lowercase)
}

fn expand_letter(character: char) -> impl Iterator<Item = char> {
    let (first, second) = match character {
        'æ' => ('a', Some('e')),
        'œ' => ('o', Some('e')),
        'ø' => ('o', None),
        'đ' | 'ð' => ('d', None),
        'ł' => ('l', None),
        'þ' => ('t', Some('h')),
        _ => (character, None),
    };
    std::iter::once(first).chain(second)
}

fn extends_character(character: char) -> bool {
    is_combining_mark(character)
        || is_ignorable(character)
        || matches!(character, '\u{FF9E}' | '\u{FF9F}')
}

fn is_ignorable(character: char) -> bool {
    matches!(
        character,
        '\u{00AD}' | '\u{200C}' | '\u{200D}' | '\u{2060}' | '\u{FEFF}' | '\u{FE00}'..='\u{FE0F}'
    )
}

fn is_optional_mark(character: char) -> bool {
    matches!(
        character,
        '\u{0300}'..='\u{036F}'
            | '\u{0591}'..='\u{05C7}'
            | '\u{0610}'..='\u{061A}'
            | '\u{0640}'
            | '\u{064B}'..='\u{065F}'
            | '\u{0670}'
    )
}

fn script_of(character: char) -> Script {
    match character {
        '\u{0E00}'..='\u{0EFF}'
        | '\u{1000}'..='\u{109F}'
        | '\u{1780}'..='\u{17FF}'
        | '\u{3005}'..='\u{3007}'
        | '\u{3040}'..='\u{30FF}'
        | '\u{31F0}'..='\u{31FF}'
        | '\u{3400}'..='\u{4DBF}'
        | '\u{4E00}'..='\u{9FFF}'
        | '\u{A9E0}'..='\u{A9FF}'
        | '\u{AA60}'..='\u{AA7F}'
        | '\u{F900}'..='\u{FAFF}'
        | '\u{FF66}'..='\u{FF9F}'
        | '\u{20000}'..='\u{3FFFF}' => Script::Unspaced,
        _ => Script::Spaced,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terms(text: &str) -> Vec<String> {
        tokenize(text).map(|token| token.term).collect()
    }

    #[test]
    fn splits_words_at_punctuation_and_symbols() {
        assert_eq!(
            terms("TCP/IP isn't e-mail: foo_bar@example.org 3.14!"),
            [
                "tcp", "ip", "isn", "t", "e", "mail", "foo", "bar", "example", "org", "3", "14"
            ]
        );
    }

    #[test]
    fn folds_case_accents_and_compatibility_forms() {
        for (text, expected) in [
            ("Zürich", "zurich"),
            ("Zu\u{308}rich", "zurich"),
            ("STRASSE", "strasse"),
            ("Straße", "strasse"),
            ("ΟΔΟΣ", "οδοσ"),
            ("οδός", "οδοσ"),
            ("İstanbul", "istanbul"),
            ("Łódź", "lodz"),
            ("Tromsø", "tromso"),
            ("Ærø", "aero"),
            ("Ёлка", "елка"),
            ("ﬁnance", "finance"),
            ("Ｗｉｄｅ", "wide"),
            ("m²", "m2"),
            ("Basalt\u{AD}säule", "basaltsaule"),
        ] {
            assert_eq!(terms(text), [expected], "{text}");
        }
    }

    #[test]
    fn keeps_marks_that_distinguish_words() {
        assert_eq!(terms("हिन्दी भाषा"), ["हिन्दी", "भाषा"]);
        assert_eq!(terms("が"), ["が"]);
        assert_ne!(terms("が"), terms("か"));
        assert_eq!(terms("한국어 위키"), ["한국어", "위키"]);
        assert_eq!(terms("مُحَمَّد"), terms("محمد"));
    }

    #[test]
    fn splits_unspaced_scripts_into_overlapping_pairs() {
        let text = "東京都2020年";
        let tokens: Vec<Token> = tokenize(text).collect();
        let terms: Vec<&str> = tokens.iter().map(|token| token.term.as_str()).collect();
        let kinds: Vec<TokenKind> = tokens.iter().map(|token| token.kind).collect();

        assert_eq!(terms, ["東京", "京都", "都", "2020", "年"]);
        assert_eq!(
            kinds,
            [
                TokenKind::Pair,
                TokenKind::Pair,
                TokenKind::PairEnd,
                TokenKind::Word,
                TokenKind::Single
            ]
        );
        assert_eq!(&text[tokens[1].range.clone()], "京都");
    }

    #[test]
    fn reads_halfwidth_katakana_like_fullwidth_katakana() {
        assert_eq!(terms("ｶﾞﾗｽ"), terms("ガラス"));
    }

    #[test]
    fn bounds_terms() {
        let longest = "a".repeat(MAX_TERM_CHARACTERS);

        assert_eq!(terms(&"a".repeat(1000)), [longest.as_str()]);
        assert_eq!(terms(&"ä".repeat(1000)), [longest.as_str()]);
    }

    #[test]
    fn title_keys_ignore_punctuation_and_accents() {
        assert_eq!(title_key("  L’Aquila – Città! "), "l aquila citta");
        assert_eq!(title_key("東京2020"), title_key("東京 2020"));
        assert_eq!(title_key("!!!"), "");
    }

    #[test]
    fn title_texts_keep_punctuation_and_accents() {
        assert_eq!(title_text("  C++\u{a0} Über\tdir "), "c++ über dir");
        assert_eq!(title_text("U\u{308}BER"), "über");
        assert_eq!(title_text("\u{200D} \0"), "");
    }
}
