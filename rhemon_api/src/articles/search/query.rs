// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt;

use serde::{Serialize, Serializer};
use uuid::Uuid;

use super::terms::{Token, TokenKind, title_key, title_text, tokenize};
use crate::content_language::ContentLanguageFilter;

const MAX_SEARCH_CHARACTERS: usize = 200;
const MAX_SEARCH_TERMS: usize = 16;
const MIN_PREFIX_CHARACTERS: usize = 3;
const MIN_HANGUL_PREFIX_CHARACTERS: usize = 2;
const DEFAULT_RESULTS: u8 = 20;
const MAX_RESULTS: u8 = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleSearch {
    pub(super) title_text: String,
    pub(super) title_key: String,
    pub(super) terms: Vec<SearchTerm>,
    pub(super) language: Option<ContentLanguageFilter>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SearchTerm {
    pub(super) text: String,
    pub(super) prefix: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ArticleSearchError {
    #[error("q must contain a search text")]
    Empty,
    #[error("q must not be longer than 200 characters")]
    TooLong,
}

impl ArticleSearch {
    pub fn parse(input: &str) -> Result<Self, ArticleSearchError> {
        let input = input.trim();
        if input.chars().count() > MAX_SEARCH_CHARACTERS {
            return Err(ArticleSearchError::TooLong);
        }
        let title_text = title_text(input);
        if title_text.is_empty() {
            return Err(ArticleSearchError::Empty);
        }
        let mut terms: Vec<SearchTerm> = Vec::new();
        for term in tokenize(input).filter_map(SearchTerm::from_token) {
            if terms.len() == MAX_SEARCH_TERMS {
                break;
            }
            if !terms.contains(&term) {
                terms.push(term);
            }
        }
        Ok(Self {
            title_text,
            title_key: title_key(input),
            terms,
            language: None,
        })
    }

    pub fn in_language(self, language: Option<ContentLanguageFilter>) -> Self {
        Self { language, ..self }
    }
}

impl SearchTerm {
    fn from_token(token: Token) -> Option<Self> {
        let prefix = match token.kind {
            TokenKind::Word => token.term.chars().count() >= min_prefix_characters(&token.term),
            TokenKind::Pair => false,
            TokenKind::PairEnd => return None,
            TokenKind::Single => true,
        };
        Some(Self {
            text: token.term,
            prefix,
        })
    }

    pub(super) fn matches(&self, term: &str) -> bool {
        if self.prefix {
            term.starts_with(&self.text)
        } else {
            term == self.text
        }
    }
}

fn min_prefix_characters(term: &str) -> usize {
    let is_hangul = |character| matches!(character, '\u{AC00}'..='\u{D7A3}');
    if term.chars().all(is_hangul) {
        MIN_HANGUL_PREFIX_CHARACTERS
    } else {
        MIN_PREFIX_CHARACTERS
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchPageSize(u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("page size must be between 1 and 50")]
pub struct SearchPageSizeError;

impl SearchPageSize {
    pub fn parse(limit: Option<&str>) -> Result<Self, SearchPageSizeError> {
        match limit {
            None => Ok(Self::default()),
            Some(limit) => limit
                .parse()
                .ok()
                .filter(|size| (1..=MAX_RESULTS).contains(size))
                .map(Self)
                .ok_or(SearchPageSizeError),
        }
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

impl Default for SearchPageSize {
    fn default() -> Self {
        Self(DEFAULT_RESULTS)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SearchCursor {
    pub(super) rank: f32,
    pub(super) article_id: Uuid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("cursor must be a value returned as next_cursor")]
pub struct SearchCursorError;

impl SearchCursor {
    pub fn parse(input: &str) -> Result<Self, SearchCursorError> {
        Self::parse_parts(input).ok_or(SearchCursorError)
    }

    fn parse_parts(input: &str) -> Option<Self> {
        let (rank, article_id) = input.split_once('.')?;
        let rank = u32::from_str_radix(rank, 16)
            .ok()
            .map(f32::from_bits)
            .filter(|rank| rank.is_finite() && *rank >= 0.0)?;
        let article_id = Uuid::try_parse(article_id).ok()?;
        Some(Self { rank, article_id })
    }
}

impl fmt::Display for SearchCursor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{:08x}.{}",
            self.rank.to_bits(),
            self.article_id.simple()
        )
    }
}

impl Serialize for SearchCursor {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terms(input: &str) -> Vec<(String, bool)> {
        ArticleSearch::parse(input)
            .unwrap()
            .terms
            .into_iter()
            .map(|term| (term.text, term.prefix))
            .collect()
    }

    fn term(text: &str, prefix: bool) -> (String, bool) {
        (text.to_owned(), prefix)
    }

    #[test]
    fn matches_longer_terms_as_prefixes() {
        assert_eq!(
            terms("Art of Göreme"),
            [term("art", true), term("of", false), term("goreme", true)]
        );
        assert_eq!(terms("서울"), [term("서울", true)]);
        assert_eq!(terms("東京都"), [term("東京", false), term("京都", false)]);
        assert_eq!(terms("都"), [term("都", true)]);
    }

    #[test]
    fn never_passes_query_operators_on() {
        assert_eq!(
            terms("a' | !b:* <-> \\ (cde) & 'x"),
            [
                term("a", false),
                term("b", false),
                term("cde", true),
                term("x", false)
            ]
        );
    }

    #[test]
    fn bounds_length_and_terms() {
        assert!(ArticleSearch::parse(&format!(" {} ", "ä".repeat(200))).is_ok());
        assert_eq!(
            ArticleSearch::parse(&"ä".repeat(201)),
            Err(ArticleSearchError::TooLong)
        );
        for blank in ["", "  ", "\0", "\u{200D}"] {
            assert_eq!(
                ArticleSearch::parse(blank),
                Err(ArticleSearchError::Empty),
                "{blank:?}"
            );
        }
        let many: Vec<String> = (0..50).map(|number| number.to_string()).collect();
        assert_eq!(
            ArticleSearch::parse(&many.join(" ")).unwrap().terms.len(),
            MAX_SEARCH_TERMS
        );
        assert_eq!(ArticleSearch::parse("a A á").unwrap().terms.len(), 1);
    }

    #[test]
    fn accepts_symbols_without_terms() {
        let search = ArticleSearch::parse("!!!").unwrap();

        assert_eq!(search.title_text, "!!!");
        assert!(search.terms.is_empty());
    }

    #[test]
    fn cursors_survive_a_round_trip() {
        let cursor = SearchCursor {
            rank: 515.123_4,
            article_id: Uuid::now_v7(),
        };

        assert_eq!(SearchCursor::parse(&cursor.to_string()), Ok(cursor));
    }

    #[test]
    fn rejects_malformed_cursors() {
        let id = Uuid::now_v7().simple();
        for cursor in [
            String::new(),
            "3f800000".to_owned(),
            format!("7fc00000.{id}"),
            format!("7f800000.{id}"),
            format!("bf800000.{id}"),
            "3f800000.abc".to_owned(),
            format!("3f800000.{id}.1"),
            format!("1.3f800000.{id}"),
        ] {
            assert_eq!(
                SearchCursor::parse(&cursor),
                Err(SearchCursorError),
                "{cursor}"
            );
        }
    }

    #[test]
    fn bounds_the_page_size() {
        assert_eq!(SearchPageSize::parse(None).unwrap().get(), 20);
        assert_eq!(SearchPageSize::parse(Some("50")).unwrap().get(), 50);
        for limit in ["0", "51", "-1", "ten", ""] {
            assert_eq!(SearchPageSize::parse(Some(limit)), Err(SearchPageSizeError));
        }
    }
}
