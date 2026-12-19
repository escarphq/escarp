// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{HashMap, hash_map::Entry};

use escarp_core::document::{Document, PassageRole, TextPassage};

use super::terms::{title_key, title_text, tokenize};

const MAX_TITLE_CHARACTERS: usize = 300;
const MAX_BODY_TEXT_BYTES: usize = 64 * 1024;
const MAX_POSITION: usize = 16_383;
const MAX_POSITIONS_PER_LEXEME: usize = 64;
const MAX_LEXEME_BYTES: usize = 1_000_000;
const LEXEME_OVERHEAD_BYTES: usize = 3;
const POSITION_BYTES: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::articles) struct SearchEntry {
    pub(super) title_text: String,
    pub(super) title_key: String,
    pub(super) title_lexemes: String,
    pub(super) lexemes: String,
    pub(super) body_text: String,
}

impl SearchEntry {
    pub(in crate::articles) fn from_document(document: &Document) -> Self {
        let title = document.title_text();
        let passages = document.text_passages();

        let mut title_lexemes = LexemeCollector::default();
        title_lexemes.add(&title, Weight::A);

        let mut lexemes = LexemeCollector::default();
        for prominent in [true, false] {
            for passage in &passages {
                let weight = Weight::from(passage.role);
                if weight.is_prominent() == prominent {
                    lexemes.add(&passage.text, weight);
                }
            }
        }

        Self {
            title_text: truncate_title(&title_text(&title)),
            title_key: truncate_title(&title_key(&title)),
            title_lexemes: title_lexemes.into_tsvector(),
            lexemes: lexemes.into_tsvector(),
            body_text: body_text(&passages),
        }
    }
}

fn truncate_title(title: &str) -> String {
    title.chars().take(MAX_TITLE_CHARACTERS).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Weight {
    A,
    B,
    C,
    D,
}

impl Weight {
    fn is_prominent(self) -> bool {
        matches!(self, Self::A | Self::B)
    }

    fn label(self) -> char {
        match self {
            Self::A => 'A',
            Self::B => 'B',
            Self::C => 'C',
            Self::D => 'D',
        }
    }
}

impl From<PassageRole> for Weight {
    fn from(role: PassageRole) -> Self {
        match role {
            PassageRole::Title => Self::A,
            PassageRole::Heading => Self::B,
            PassageRole::Body => Self::C,
            PassageRole::AlternativeText => Self::D,
        }
    }
}

#[derive(Default)]
struct LexemeCollector {
    lexemes: HashMap<String, Vec<(usize, Weight)>>,
    tokens: usize,
    bytes: usize,
}

impl LexemeCollector {
    fn add(&mut self, text: &str, weight: Weight) {
        for token in tokenize(text) {
            self.tokens += 1;
            let position = self.tokens.min(MAX_POSITION);
            match self.lexemes.entry(token.term) {
                Entry::Occupied(mut entry) => {
                    let positions = entry.get_mut();
                    let repeated = positions.last().is_some_and(|&(last, _)| last == position);
                    if repeated
                        || positions.len() == MAX_POSITIONS_PER_LEXEME
                        || self.bytes + POSITION_BYTES > MAX_LEXEME_BYTES
                    {
                        continue;
                    }
                    self.bytes += POSITION_BYTES;
                    positions.push((position, weight));
                }
                Entry::Vacant(entry) => {
                    let bytes = entry.key().len() + LEXEME_OVERHEAD_BYTES + POSITION_BYTES;
                    if self.bytes + bytes > MAX_LEXEME_BYTES {
                        continue;
                    }
                    self.bytes += bytes;
                    entry.insert(vec![(position, weight)]);
                }
            }
        }
    }

    fn into_tsvector(self) -> String {
        let mut tsvector = String::with_capacity(self.bytes * 2);
        for (lexeme, positions) in self.lexemes {
            tsvector.push('\'');
            tsvector.push_str(&lexeme);
            tsvector.push('\'');
            for (index, (position, weight)) in positions.into_iter().enumerate() {
                tsvector.push(if index == 0 { ':' } else { ',' });
                tsvector.push_str(&position.to_string());
                tsvector.push(weight.label());
            }
            tsvector.push(' ');
        }
        tsvector
    }
}

fn body_text(passages: &[TextPassage]) -> String {
    let words = passages
        .iter()
        .filter(|passage| passage.role == PassageRole::Body)
        .flat_map(|passage| passage.text.split_whitespace());
    let mut text = String::new();
    for word in words {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(word);
        if text.len() > MAX_BODY_TEXT_BYTES {
            text.truncate(text.floor_char_boundary(MAX_BODY_TEXT_BYTES));
            break;
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect(passages: &[(&str, Weight)]) -> Vec<String> {
        let mut collector = LexemeCollector::default();
        for (text, weight) in passages {
            collector.add(text, *weight);
        }
        let mut lexemes: Vec<String> = collector
            .into_tsvector()
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        lexemes.sort();
        lexemes
    }

    #[test]
    fn records_positions_and_weights() {
        assert_eq!(
            collect(&[("Blue granite", Weight::A), ("Granite!", Weight::C)]),
            ["'blue':1A", "'granite':2A,3C"]
        );
    }

    #[test]
    fn bounds_positions_per_lexeme_and_in_total() {
        let mut collector = LexemeCollector::default();
        collector.add(&"a ".repeat(200), Weight::C);
        assert_eq!(collector.lexemes["a"].len(), MAX_POSITIONS_PER_LEXEME);

        collector.add(&"b ".repeat(MAX_POSITION), Weight::C);
        collector.add("c c c", Weight::C);
        assert_eq!(collector.lexemes["c"], [(MAX_POSITION, Weight::C)]);
    }

    #[test]
    fn bounds_the_size_of_all_lexemes() {
        let mut collector = LexemeCollector::default();
        for number in 0..200_000 {
            collector.add(&format!("lexeme{number}"), Weight::C);
        }

        assert!(collector.bytes <= MAX_LEXEME_BYTES);
        assert!(collector.lexemes.contains_key("lexeme0"));
        assert!(!collector.lexemes.contains_key("lexeme199999"));
    }

    #[test]
    fn joins_and_bounds_the_body_text() {
        let passage = |role, text: &str| TextPassage {
            role,
            text: text.to_owned(),
        };
        assert_eq!(
            body_text(&[
                passage(PassageRole::Title, "Title"),
                passage(PassageRole::Body, " First \u{a0} paragraph. "),
                passage(PassageRole::AlternativeText, "Hidden"),
                passage(PassageRole::Body, "Second."),
            ]),
            "First paragraph. Second."
        );

        let long = body_text(&[passage(
            PassageRole::Body,
            &format!("a{}", "ä".repeat(MAX_BODY_TEXT_BYTES)),
        )]);
        assert_eq!(long.len(), MAX_BODY_TEXT_BYTES - 1);
    }
}
