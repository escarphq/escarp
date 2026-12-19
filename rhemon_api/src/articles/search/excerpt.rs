// SPDX-License-Identifier: AGPL-3.0-only

use std::{collections::VecDeque, ops::Range};

use unicode_segmentation::UnicodeSegmentation;

use super::{
    query::{ArticleSearch, SearchTerm},
    terms::tokenize,
};

const EXCERPT_GRAPHEMES: usize = 200;
const LEADING_GRAPHEMES: usize = 40;
const MAX_WINDOW_BYTES: usize = 150;
const ELLIPSIS: &str = "…";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcerptSegment {
    pub text: String,
    pub is_match: bool,
}

struct TermMatch {
    start: usize,
    term: usize,
}

pub(super) fn create_excerpt(text: &str, search: &ArticleSearch) -> Vec<ExcerptSegment> {
    let focus = find_best_window(text, &search.terms).unwrap_or(0..0);
    let range = excerpt_range(text, focus);
    let matches = matching_ranges(&text[range.clone()], &search.terms);
    build_segments(text, range, &matches)
}

fn find_best_window(text: &str, terms: &[SearchTerm]) -> Option<Range<usize>> {
    let mut window: VecDeque<TermMatch> = VecDeque::new();
    let mut occurrences = vec![0_usize; terms.len()];
    let mut distinct = 0;
    let mut best: Option<(usize, Range<usize>)> = None;

    for token in tokenize(text) {
        let Some(term) = terms.iter().position(|term| term.matches(&token.term)) else {
            continue;
        };
        let Range { start, end } = token.range;
        while let Some(first) = window.pop_front_if(|first| end - first.start > MAX_WINDOW_BYTES) {
            occurrences[first.term] -= 1;
            distinct -= usize::from(occurrences[first.term] == 0);
        }
        distinct += usize::from(occurrences[term] == 0);
        occurrences[term] += 1;
        window.push_back(TermMatch { start, term });

        if best.as_ref().is_none_or(|(most, _)| distinct > *most) {
            let window_start = window.front().map_or(start, |first| first.start);
            best = Some((distinct, window_start..end));
        }
        if distinct == terms.len() {
            break;
        }
    }
    best.map(|(_, range)| range)
}

fn excerpt_range(text: &str, focus: Range<usize>) -> Range<usize> {
    let earliest_start = text[..focus.start]
        .grapheme_indices(true)
        .rev()
        .take(LEADING_GRAPHEMES)
        .last()
        .map_or(focus.start, |(index, _)| index);
    let start = match text[earliest_start..focus.start].find(' ') {
        Some(space) if earliest_start > 0 => earliest_start + space + 1,
        _ => earliest_start,
    };

    let Some((length, _)) = text[start..].grapheme_indices(true).nth(EXCERPT_GRAPHEMES) else {
        return start..text.len();
    };
    let latest_end = start + length;
    let focus_end = focus.end.clamp(start, latest_end);
    let end = text[focus_end..latest_end]
        .rfind(' ')
        .map_or(latest_end, |space| focus_end + space);
    start..end
}

fn matching_ranges(text: &str, terms: &[SearchTerm]) -> Vec<Range<usize>> {
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for token in tokenize(text) {
        if !terms.iter().any(|term| term.matches(&token.term)) {
            continue;
        }
        match ranges.last_mut() {
            Some(last) if token.range.start <= last.end => {
                last.end = last.end.max(token.range.end);
            }
            _ => ranges.push(token.range),
        }
    }
    ranges
}

fn build_segments(
    text: &str,
    range: Range<usize>,
    matches: &[Range<usize>],
) -> Vec<ExcerptSegment> {
    let excerpt = &text[range.clone()];
    let mut segments = Vec::with_capacity(matches.len() * 2 + 1);
    let mut plain = String::new();
    if range.start > 0 {
        plain.push_str(ELLIPSIS);
    }
    let mut position = 0;
    for matched in matches {
        plain.push_str(&excerpt[position..matched.start]);
        push_segment(&mut segments, std::mem::take(&mut plain), false);
        push_segment(&mut segments, excerpt[matched.clone()].to_owned(), true);
        position = matched.end;
    }
    plain.push_str(&excerpt[position..]);
    if range.end < text.len() {
        plain.push_str(ELLIPSIS);
    }
    push_segment(&mut segments, plain, false);
    segments
}

fn push_segment(segments: &mut Vec<ExcerptSegment>, text: String, is_match: bool) {
    if !text.is_empty() {
        segments.push(ExcerptSegment { text, is_match });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn excerpt(text: &str, query: &str) -> Vec<ExcerptSegment> {
        create_excerpt(text, &ArticleSearch::parse(query).unwrap())
    }

    fn joined(segments: &[ExcerptSegment]) -> String {
        segments
            .iter()
            .map(|segment| segment.text.as_str())
            .collect()
    }

    fn matches(segments: &[ExcerptSegment]) -> Vec<&str> {
        segments
            .iter()
            .filter(|segment| segment.is_match)
            .map(|segment| segment.text.as_str())
            .collect()
    }

    #[test]
    fn marks_matches_in_short_texts() {
        let segments = excerpt("Zürich lies in Switzerland.", "zurich switz");

        assert_eq!(joined(&segments), "Zürich lies in Switzerland.");
        assert_eq!(matches(&segments), ["Zürich", "Switzerland"]);
    }

    #[test]
    fn prefers_the_window_with_the_most_terms() {
        let filler = "lorem ipsum dolor ".repeat(40);
        let text = format!("Granite. {filler}Granite columns cool slowly. {filler}");
        let segments = excerpt(&text, "granite columns");
        let excerpt = joined(&segments);

        assert_eq!(matches(&segments), ["Granite", "columns"]);
        assert!(excerpt.starts_with('…') && excerpt.ends_with('…'));
        assert!(excerpt.graphemes(true).count() <= EXCERPT_GRAPHEMES + 2);
        assert!(!excerpt.contains("… "));
    }

    #[test]
    fn falls_back_to_the_beginning_without_matches() {
        let segments = excerpt(&"word ".repeat(100), "granite");

        assert_eq!(segments.len(), 1);
        assert!(segments[0].text.starts_with("word word"));
        assert!(segments[0].text.ends_with("word…"));
        assert!(excerpt("", "granite").is_empty());
    }

    #[test]
    fn merges_overlapping_pairs() {
        assert_eq!(matches(&excerpt("昔の東京都の地図", "東京都")), ["東京都"]);
    }

    #[test]
    fn bounds_texts_without_spaces() {
        let segments = excerpt(&format!("{0}東京{0}", "山".repeat(500)), "東京");

        assert_eq!(matches(&segments), ["東京"]);
        assert_eq!(
            joined(&segments).graphemes(true).count(),
            EXCERPT_GRAPHEMES + 2
        );
    }

    #[test]
    fn keeps_user_perceived_characters_intact() {
        let family = "👩‍👩‍👧‍👦";
        let text = format!("{}granite{}", family.repeat(80), family.repeat(300));
        let excerpt = joined(&excerpt(&text, "granite"));

        assert!(
            excerpt
                .trim_matches('…')
                .graphemes(true)
                .all(|grapheme| grapheme == family || grapheme.is_ascii())
        );
    }

    #[test]
    fn returns_markup_as_plain_text() {
        assert_eq!(
            joined(&excerpt("<script>alert(1)</script>", "alert")),
            "<script>alert(1)</script>"
        );
    }
}
