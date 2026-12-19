// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt;

use serde::{Serialize, Serializer};
use uuid::Uuid;

use super::terms::{Token, TokenKind, title_key, title_text, tokenize};

const MAX_SEARCH_CHARACTERS: usize = 200;
const MAX_SEARCH_TERMS: usize = 16;
const MIN_PREFIX_CHARACTERS: usize = 3;
const MIN_HANGUL_PREFIX_CHARACTERS: usize = 2;
const DEFAULT_RESULTS: u8 = 20;
const MAX_RESULTS: u8 = 50;
const MAX_TIER: i32 = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleSearch {
    pub(super) title_text: String,
    pub(super) title_key: String,
    pub(super) terms: Vec<SearchTerm>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SearchTerm {
    text: String,
    prefix: bool,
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
        })
    }

    pub(super) fn match_query(&self) -> Option<String> {
        self.join_terms(SearchTerm::match_expression)
    }

    pub(super) fn rank_query(&self) -> Option<String> {
        self.join_terms(SearchTerm::rank_expression)
    }

    fn join_terms(&self, expression: impl Fn(&SearchTerm) -> String) -> Option<String> {
        if self.terms.is_empty() {
            return None;
        }
        let expressions: Vec<String> = self.terms.iter().map(expression).collect();
        Some(expressions.join(" & "))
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

    fn match_expression(&self) -> String {
        if self.prefix {
            format!("'{}':*", self.text)
        } else {
            format!("'{}'", self.text)
        }
    }

    fn rank_expression(&self) -> String {
        if self.prefix {
            format!("('{0}' | '{0}':*)", self.text)
        } else {
            format!("'{}'", self.text)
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
    pub(super) tier: i32,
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
        let mut parts = input.splitn(3, '.');
        let tier = parts
            .next()?
            .parse()
            .ok()
            .filter(|tier| (0..=MAX_TIER).contains(tier))?;
        let rank = u32::from_str_radix(parts.next()?, 16)
            .ok()
            .map(f32::from_bits)
            .filter(|rank| rank.is_finite())?;
        let article_id = Uuid::try_parse(parts.next()?).ok()?;
        Some(Self {
            tier,
            rank,
            article_id,
        })
    }
}

impl fmt::Display for SearchCursor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}.{:08x}.{}",
            self.tier,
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

    fn match_query(input: &str) -> Option<String> {
        ArticleSearch::parse(input).unwrap().match_query()
    }

    #[test]
    fn requires_every_term_and_matches_longer_terms_as_prefixes() {
        assert_eq!(
            match_query("Art of Göreme").as_deref(),
            Some("'art':* & 'of' & 'goreme':*")
        );
        assert_eq!(match_query("서울").as_deref(), Some("'서울':*"));
        assert_eq!(match_query("東京都").as_deref(), Some("'東京' & '京都'"));
        assert_eq!(match_query("都").as_deref(), Some("'都':*"));
    }

    #[test]
    fn ranks_complete_words_above_prefixes() {
        let search = ArticleSearch::parse("art of").unwrap();

        assert_eq!(
            search.rank_query().as_deref(),
            Some("('art' | 'art':*) & 'of'")
        );
    }

    #[test]
    fn never_passes_query_operators_on() {
        assert_eq!(
            match_query("a' | !b:* <-> \\ (cde) & 'x").as_deref(),
            Some("'a' & 'b' & 'cde':* & 'x'")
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
        assert_eq!(search.match_query(), None);
    }

    #[test]
    fn cursors_survive_a_round_trip() {
        let cursor = SearchCursor {
            tier: 3,
            rank: 0.123_456_79,
            article_id: Uuid::now_v7(),
        };

        assert_eq!(SearchCursor::parse(&cursor.to_string()), Ok(cursor));
    }

    #[test]
    fn rejects_malformed_cursors() {
        let id = Uuid::now_v7().simple();
        for cursor in [
            String::new(),
            "1".to_owned(),
            format!("5.3f800000.{id}"),
            format!("-1.3f800000.{id}"),
            format!("1.7fc00000.{id}"),
            format!("1.7f800000.{id}"),
            "1.3f800000.abc".to_owned(),
            format!("1.3f800000.{id}.1"),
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
