// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use serde_json::Value;
use unicode_segmentation::UnicodeSegmentation;

use super::view::{Fields, node_type};

const MAX_EDIT_DISTANCE: usize = 1_000;
const TEXT_FIELDS: [&str; 20] = [
    "title",
    "description",
    "tex",
    "alt",
    "caption",
    "label",
    "value",
    "unit",
    "name",
    "content",
    "attribution",
    "xAxis",
    "yAxis",
    "categories",
    "series",
    "items",
    "entries",
    "blocks",
    "rows",
    "cells",
];
const TEXT_BREAKING_FIELDS: [&str; 11] = [
    "title",
    "description",
    "tex",
    "alt",
    "caption",
    "label",
    "value",
    "unit",
    "name",
    "content",
    "attribution",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TextOperation {
    Equal,
    Insert,
    Delete,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TextSegment {
    pub operation: TextOperation,
    #[serde(flatten)]
    pub content: SegmentContent,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SegmentContent {
    Text {
        text: String,
    },
    Citation {
        sources: Value,
        #[serde(skip_serializing_if = "Option::is_none")]
        locator: Option<Value>,
    },
    Math {
        tex: String,
        #[serde(skip_serializing_if = "String::is_empty")]
        alt: String,
    },
    Redaction,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Token<'a> {
    Text(&'a str),
    Citation {
        sources: &'a Value,
        locator: Option<&'a Value>,
    },
    Math {
        tex: &'a str,
        alt: &'a str,
    },
    Redaction,
}

impl Token<'_> {
    fn to_content(self) -> SegmentContent {
        match self {
            Self::Text(text) => SegmentContent::Text {
                text: text.to_owned(),
            },
            Self::Citation { sources, locator } => SegmentContent::Citation {
                sources: sources.clone(),
                locator: locator.cloned(),
            },
            Self::Math { tex, alt } => SegmentContent::Math {
                tex: tex.to_owned(),
                alt: alt.to_owned(),
            },
            Self::Redaction => SegmentContent::Redaction,
        }
    }
}

pub(super) struct TextComparison {
    remaining_effort: usize,
}

impl TextComparison {
    pub(super) fn new(effort: usize) -> Self {
        Self {
            remaining_effort: effort,
        }
    }

    pub(super) fn compare(&mut self, from: &Fields, to: &Fields) -> Option<Vec<TextSegment>> {
        if !has_text(node_type(from)) {
            return None;
        }
        let from = tokenize(from);
        let to = tokenize(to);
        let mut segments = Vec::new();
        for (operation, tokens) in self.find_edits(&from, &to) {
            for token in tokens {
                push_token(&mut segments, operation, *token);
            }
        }
        Some(segments)
    }

    fn find_edits<'t, 'a>(
        &mut self,
        from: &'t [Token<'a>],
        to: &'t [Token<'a>],
    ) -> Vec<(TextOperation, &'t [Token<'a>])> {
        let prefix = from.iter().zip(to).take_while(|(a, b)| a == b).count();
        let (equal_prefix, from) = from.split_at(prefix);
        let to = &to[prefix..];
        let suffix = from
            .iter()
            .rev()
            .zip(to.iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let (from, equal_suffix) = from.split_at(from.len() - suffix);
        let to = &to[..to.len() - suffix];

        let mut edits = vec![(TextOperation::Equal, equal_prefix)];
        if from.is_empty() || to.is_empty() {
            edits.push((TextOperation::Delete, from));
            edits.push((TextOperation::Insert, to));
        } else if let Some(steps) = self.find_shortest_edits(from, to) {
            edits.extend(steps);
        } else {
            edits.push((TextOperation::Delete, from));
            edits.push((TextOperation::Insert, to));
        }
        edits.push((TextOperation::Equal, equal_suffix));
        edits
    }

    fn find_shortest_edits<'t, 'a>(
        &mut self,
        from: &'t [Token<'a>],
        to: &'t [Token<'a>],
    ) -> Option<Vec<(TextOperation, &'t [Token<'a>])>> {
        let max_distance = (from.len() + to.len()).min(MAX_EDIT_DISTANCE);
        let mut furthest = vec![0_usize; 2 * max_distance + 3];
        let origin = max_distance + 1;
        let mut trace: Vec<Vec<usize>> = Vec::new();
        for distance in 0..=max_distance {
            trace.push(furthest[origin - distance - 1..=origin + distance + 1].to_vec());
            for step in 0..=distance {
                let index = origin + 2 * step - distance;
                let mut x = if step == 0
                    || (step != distance && furthest[index - 1] < furthest[index + 1])
                {
                    furthest[index + 1]
                } else {
                    furthest[index - 1] + 1
                };
                let Some(mut y) = (x + origin).checked_sub(index) else {
                    furthest[index] = x;
                    continue;
                };
                self.remaining_effort = self.remaining_effort.checked_sub(1)?;
                while x < from.len() && y < to.len() && from[x] == to[y] {
                    x += 1;
                    y += 1;
                    self.remaining_effort = self.remaining_effort.checked_sub(1)?;
                }
                furthest[index] = x;
                if x >= from.len() && y >= to.len() {
                    return Some(trace_back(&trace, from, to));
                }
            }
        }
        None
    }
}

fn trace_back<'t, 'a>(
    trace: &[Vec<usize>],
    from: &'t [Token<'a>],
    to: &'t [Token<'a>],
) -> Vec<(TextOperation, &'t [Token<'a>])> {
    let mut edits = Vec::new();
    let (mut x, mut y) = (from.len(), to.len());
    for (distance, furthest) in trace.iter().enumerate().rev() {
        let index = x + distance + 1 - y;
        let step_down =
            index == 1 || (index != 2 * distance + 1 && furthest[index - 1] < furthest[index + 1]);
        let (previous_index, previous_x) = if step_down {
            (index + 1, furthest[index + 1])
        } else {
            (index - 1, furthest[index - 1])
        };
        if distance == 0 {
            edits.push((TextOperation::Equal, &from[..x]));
            break;
        }
        let previous_y = previous_x + distance + 1 - previous_index;
        let (start_x, start_y) = if step_down {
            (previous_x, previous_y + 1)
        } else {
            (previous_x + 1, previous_y)
        };
        edits.push((TextOperation::Equal, &from[start_x..x]));
        if step_down {
            edits.push((TextOperation::Insert, &to[previous_y..start_y]));
        } else {
            edits.push((TextOperation::Delete, &from[previous_x..start_x]));
        }
        (x, y) = (previous_x, previous_y);
    }
    edits.reverse();
    edits
}

fn has_text(node_type: &str) -> bool {
    matches!(
        node_type,
        "heading" | "text" | "figure" | "facts" | "table" | "chart" | "formula"
    )
}

fn tokenize(fields: &Fields) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    collect_fields(fields, &mut tokens);
    while tokens.last() == Some(&Token::Text("\n")) {
        tokens.pop();
    }
    tokens
}

fn collect_fields<'a>(fields: &'a Fields, tokens: &mut Vec<Token<'a>>) {
    for field in TEXT_FIELDS {
        let Some(value) = fields.get(field) else {
            continue;
        };
        collect_value(value, tokens);
        if TEXT_BREAKING_FIELDS.contains(&field) {
            tokens.push(Token::Text("\n"));
        }
    }
}

fn read_text<'a>(fields: &'a Fields, field: &str) -> &'a str {
    fields
        .get(field)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn collect_value<'a>(value: &'a Value, tokens: &mut Vec<Token<'a>>) {
    match value {
        Value::String(text) => tokens.extend(text.split_word_bounds().map(Token::Text)),
        Value::Array(values) => {
            for value in values {
                collect_value(value, tokens);
                if value.is_string() {
                    tokens.push(Token::Text("\n"));
                }
            }
        }
        Value::Object(fields) => match node_type(fields) {
            "text" => {
                if let Some(text) = fields.get("text") {
                    collect_value(text, tokens);
                }
            }
            "citation" => {
                if let Some(sources) = fields.get("sources") {
                    tokens.push(Token::Citation {
                        sources,
                        locator: fields.get("locator"),
                    });
                }
            }
            "math" => tokens.push(Token::Math {
                tex: read_text(fields, "tex"),
                alt: read_text(fields, "alt"),
            }),
            "redaction" => tokens.push(Token::Redaction),
            _ => collect_fields(fields, tokens),
        },
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

fn push_token(segments: &mut Vec<TextSegment>, operation: TextOperation, token: Token<'_>) {
    if let (
        Token::Text(addition),
        Some(TextSegment {
            operation: last,
            content: SegmentContent::Text { text },
        }),
    ) = (token, segments.last_mut())
        && *last == operation
    {
        text.push_str(addition);
        return;
    }
    segments.push(TextSegment {
        operation,
        content: token.to_content(),
    });
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const EFFORT: usize = 1_000_000;

    fn heading(text: &str) -> Fields {
        let Value::Object(fields) =
            json!({ "type": "heading", "content": [{ "type": "text", "text": text }] })
        else {
            unreachable!()
        };
        fields
    }

    fn compare(from: &str, to: &str, effort: usize) -> Vec<(TextOperation, String)> {
        TextComparison::new(effort)
            .compare(&heading(from), &heading(to))
            .unwrap()
            .into_iter()
            .map(|segment| match segment.content {
                SegmentContent::Text { text } => (segment.operation, text),
                other => panic!("{other:?}"),
            })
            .collect()
    }

    fn reassemble(segments: &[(TextOperation, String)], skipped: TextOperation) -> String {
        segments
            .iter()
            .filter(|(operation, _)| *operation != skipped)
            .map(|(_, text)| text.as_str())
            .collect()
    }

    #[test]
    fn compares_words() {
        assert_eq!(
            compare("The quick brown fox", "The slow brown fox jumps", EFFORT),
            [
                (TextOperation::Equal, "The ".to_owned()),
                (TextOperation::Delete, "quick".to_owned()),
                (TextOperation::Insert, "slow".to_owned()),
                (TextOperation::Equal, " brown fox".to_owned()),
                (TextOperation::Insert, " jumps".to_owned()),
            ]
        );
    }

    #[test]
    fn reports_unchanged_text_as_equal() {
        assert_eq!(
            compare("same text", "same text", EFFORT),
            [(TextOperation::Equal, "same text".to_owned())]
        );
    }

    #[test]
    fn segments_always_reassemble_both_texts() {
        let words = ["a", "b", "c", "d"];
        let mut state = 7_usize;
        let mut sentence = |length: usize| {
            (0..length)
                .map(|_| {
                    state = (state * 1_103_515_245 + 12_345) % 2_147_483_648;
                    words[(state >> 8) % words.len()]
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        for length in 0..60 {
            let from = sentence(length);
            let to = sentence(60 - length);
            let segments = compare(&from, &to, EFFORT);
            assert_eq!(reassemble(&segments, TextOperation::Insert), from);
            assert_eq!(reassemble(&segments, TextOperation::Delete), to);
        }
    }

    #[test]
    fn replaces_the_whole_text_once_the_effort_is_spent() {
        assert_eq!(
            compare("x one two three", "x four five six", 2),
            [
                (TextOperation::Equal, "x ".to_owned()),
                (TextOperation::Delete, "one two three".to_owned()),
                (TextOperation::Insert, "four five six".to_owned()),
            ]
        );
    }

    #[test]
    fn keeps_citations_and_redactions_as_own_segments() {
        let fields = |source: &str| {
            let Value::Object(fields) = json!({
                "type": "text",
                "blocks": [{ "type": "paragraph", "content": [
                    { "type": "text", "text": "Known" },
                    { "type": "citation", "id": "c", "sources": [source] },
                    { "type": "redaction" }
                ] }]
            }) else {
                unreachable!()
            };
            fields
        };
        let segments = TextComparison::new(EFFORT)
            .compare(&fields("one"), &fields("two"))
            .unwrap();

        assert_eq!(
            serde_json::to_value(segments).unwrap(),
            json!([
                { "operation": "equal", "kind": "text", "text": "Known" },
                { "operation": "delete", "kind": "citation", "sources": ["one"] },
                { "operation": "insert", "kind": "citation", "sources": ["two"] },
                { "operation": "equal", "kind": "redaction" }
            ])
        );
    }
}
