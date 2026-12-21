// SPDX-License-Identifier: AGPL-3.0-only

use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use crate::accounts::{is_blank_character, is_spoofing_character};

const MAX_CHARACTERS: usize = 5000;
const MAX_BLOCKS: usize = 50;
const MAX_LIST_ITEMS: usize = 100;
const MAX_INLINE_RUNS: usize = 500;
const MAX_HREF_CHARACTERS: usize = 2000;
const MAX_STORED_BYTES: usize = 32 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(super) enum CommentBodyError {
    #[error("the body must consist of paragraphs and lists of text with supported marks")]
    Malformed,
    #[error("the body must contain visible text")]
    Blank,
    #[error("the body must not have more than 5000 characters")]
    TooLong,
    #[error("the body with its links must not need more than 32 KiB")]
    TooLarge,
    #[error("the body must not have more than 50 blocks")]
    TooManyBlocks,
    #[error("the body must not have more than 100 list items")]
    TooManyListItems,
    #[error("the body must not have more than 500 text runs")]
    TooManyInlineRuns,
    #[error("the text contains a disallowed character")]
    DisallowedCharacter,
    #[error("a text run must not have more than one link")]
    SeveralLinks,
    #[error(
        "links must be http or https URLs without credentials and with at most 2000 characters"
    )]
    InvalidLink,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(super) struct CommentBody(Vec<Block>);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum Block {
    Paragraph { content: Vec<Inline> },
    List { ordered: bool, items: Vec<ListItem> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ListItem {
    content: Vec<Inline>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum Inline {
    Text {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        marks: Vec<Mark>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum Mark {
    Emphasis {},
    Strong {},
    Code {},
    Link { href: String },
}

impl CommentBody {
    pub(super) fn parse(value: Value) -> Result<Self, CommentBodyError> {
        let body: Self = serde_json::from_value(value).map_err(|_| CommentBodyError::Malformed)?;
        body.check_limits()?;

        let mut blocks = Vec::with_capacity(body.0.len());
        for block in body.0 {
            blocks.extend(normalize_block(block)?);
        }
        if blocks.is_empty() {
            return Err(CommentBodyError::Blank);
        }
        let body = Self(blocks);
        let stored_bytes = serde_json::to_vec(&body)
            .map_err(|_| CommentBodyError::Malformed)?
            .len();
        if stored_bytes > MAX_STORED_BYTES {
            return Err(CommentBodyError::TooLarge);
        }
        Ok(body)
    }

    fn check_limits(&self) -> Result<(), CommentBodyError> {
        if self.0.len() > MAX_BLOCKS {
            return Err(CommentBodyError::TooManyBlocks);
        }
        let list_items: usize = self
            .0
            .iter()
            .map(|block| match block {
                Block::Paragraph { .. } => 0,
                Block::List { items, .. } => items.len(),
            })
            .sum();
        if list_items > MAX_LIST_ITEMS {
            return Err(CommentBodyError::TooManyListItems);
        }
        if self.lines().map(<[Inline]>::len).sum::<usize>() > MAX_INLINE_RUNS {
            return Err(CommentBodyError::TooManyInlineRuns);
        }
        let characters: usize = self
            .lines()
            .flatten()
            .map(|Inline::Text { text, .. }| text.chars().count())
            .sum();
        if characters > MAX_CHARACTERS {
            return Err(CommentBodyError::TooLong);
        }
        Ok(())
    }

    fn lines(&self) -> impl Iterator<Item = &[Inline]> {
        self.0.iter().flat_map(|block| match block {
            Block::Paragraph { content } => vec![content.as_slice()],
            Block::List { items, .. } => items.iter().map(|item| item.content.as_slice()).collect(),
        })
    }

    pub(super) fn plain_text(&self) -> String {
        self.lines()
            .map(|content| content.iter().map(describe_run).collect())
            .collect::<Vec<String>>()
            .join("\n")
    }
}

fn describe_run(Inline::Text { text, marks }: &Inline) -> String {
    let target = marks.iter().find_map(|mark| match mark {
        Mark::Link { href } => Some(href),
        _ => None,
    });
    match target {
        Some(href) if href != text => format!("{text} <{href}>"),
        _ => text.clone(),
    }
}

fn normalize_block(block: Block) -> Result<Option<Block>, CommentBodyError> {
    match block {
        Block::Paragraph { content } => {
            Ok(normalize_content(content)?.map(|content| Block::Paragraph { content }))
        }
        Block::List { ordered, items } => {
            let mut visible_items = Vec::with_capacity(items.len());
            for item in items {
                visible_items
                    .extend(normalize_content(item.content)?.map(|content| ListItem { content }));
            }
            Ok((!visible_items.is_empty()).then_some(Block::List {
                ordered,
                items: visible_items,
            }))
        }
    }
}

fn normalize_content(content: Vec<Inline>) -> Result<Option<Vec<Inline>>, CommentBodyError> {
    let mut runs: Vec<Inline> = Vec::with_capacity(content.len());
    for Inline::Text { text, marks } in content {
        if text.chars().any(is_disallowed_character) {
            return Err(CommentBodyError::DisallowedCharacter);
        }
        let marks = normalize_marks(marks)?;
        if text.is_empty() {
            continue;
        }
        match runs.last_mut() {
            Some(Inline::Text {
                text: previous_text,
                marks: previous_marks,
            }) if *previous_marks == marks => previous_text.push_str(&text),
            _ => runs.push(Inline::Text { text, marks }),
        }
    }
    let is_visible = runs
        .iter()
        .any(|Inline::Text { text, .. }| !text.chars().all(is_blank_character));
    Ok(is_visible.then_some(runs))
}

fn normalize_marks(marks: Vec<Mark>) -> Result<Vec<Mark>, CommentBodyError> {
    let mut marks = marks
        .into_iter()
        .map(|mark| match mark {
            Mark::Link { href } => normalize_href(&href).map(|href| Mark::Link { href }),
            mark => Ok(mark),
        })
        .collect::<Result<Vec<_>, _>>()?;
    marks.sort_unstable();
    marks.dedup();
    let links = marks
        .iter()
        .filter(|mark| matches!(mark, Mark::Link { .. }))
        .count();
    if links > 1 {
        return Err(CommentBodyError::SeveralLinks);
    }
    Ok(marks)
}

fn normalize_href(href: &str) -> Result<String, CommentBodyError> {
    let has_disallowed_character = href
        .chars()
        .any(|character| character.is_whitespace() || is_disallowed_character(character));
    if has_disallowed_character {
        return Err(CommentBodyError::InvalidLink);
    }
    let url = Url::parse(href).map_err(|_| CommentBodyError::InvalidLink)?;
    let is_allowed = matches!(url.scheme(), "http" | "https")
        && url.host().is_some()
        && url.username().is_empty()
        && url.password().is_none();
    let href = String::from(url);
    if !is_allowed || href.chars().count() > MAX_HREF_CHARACTERS {
        return Err(CommentBodyError::InvalidLink);
    }
    Ok(href)
}

fn is_disallowed_character(character: char) -> bool {
    character.is_control() || is_spoofing_character(character)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn paragraph(content: Value) -> Value {
        json!([{ "type": "paragraph", "content": content }])
    }

    fn text(text: &str) -> Value {
        json!({ "type": "text", "text": text })
    }

    fn link(href: &str) -> Value {
        paragraph(json!([{
            "type": "text", "text": "source", "marks": [{ "type": "link", "href": href }]
        }]))
    }

    fn parse_error(value: Value) -> CommentBodyError {
        CommentBody::parse(value).unwrap_err()
    }

    fn canonical(value: Value) -> Value {
        serde_json::to_value(CommentBody::parse(value).unwrap()).unwrap()
    }

    #[test]
    fn keeps_canonical_bodies_unchanged() {
        let body = json!([
            { "type": "paragraph", "content": [
                text("Compare "),
                { "type": "text", "text": "this map", "marks": [
                    { "type": "emphasis" },
                    { "type": "strong" },
                    { "type": "code" },
                    { "type": "link", "href": "https://example.org/map?a=1#b" }
                ] }
            ] },
            { "type": "list", "ordered": true, "items": [
                { "content": [text("山田")] },
                { "content": [text("<b>not markup</b>")] }
            ] }
        ]);

        assert_eq!(canonical(body.clone()), body);
    }

    #[test]
    fn bounds_the_stored_size_after_normalizing_links() {
        let href = format!("https://example.org/{}", "<".repeat(600));
        let links = |count: usize| {
            let runs: Vec<Value> = (0..count)
                .map(|index| {
                    json!({ "type": "text", "text": "a", "marks": [
                        { "type": "link", "href": format!("{href}{index}") }
                    ] })
                })
                .collect();
            paragraph(json!(runs))
        };

        assert!(CommentBody::parse(links(15)).is_ok());
        let compact_request = links(20);
        assert!(compact_request.to_string().len() < MAX_STORED_BYTES);
        assert_eq!(parse_error(compact_request), CommentBodyError::TooLarge);
        assert!(CommentBody::parse(paragraph(json!([text(&"😀".repeat(5000))]))).is_ok());
    }

    #[test]
    fn merges_runs_and_orders_marks() {
        let body = paragraph(json!([
            { "type": "text", "text": "a", "marks": [{ "type": "strong" }, { "type": "emphasis" }] },
            { "type": "text", "text": "", "marks": [{ "type": "code" }] },
            { "type": "text", "text": "b", "marks": [
                { "type": "emphasis" }, { "type": "strong" }, { "type": "emphasis" }
            ] },
            { "type": "text", "text": " c", "marks": [] },
            text(" d")
        ]));

        assert_eq!(
            canonical(body),
            paragraph(json!([
                { "type": "text", "text": "ab", "marks": [
                    { "type": "emphasis" }, { "type": "strong" }
                ] },
                text(" c d")
            ]))
        );
    }

    #[test]
    fn drops_blank_blocks_and_items() {
        let body = json!([
            { "type": "paragraph", "content": [] },
            { "type": "list", "ordered": false, "items": [
                { "content": [text(" ")] },
                { "content": [text("kept")] }
            ] },
            { "type": "list", "ordered": false, "items": [] }
        ]);

        assert_eq!(
            canonical(body),
            json!([{ "type": "list", "ordered": false, "items": [
                { "content": [text("kept")] }
            ] }])
        );
    }

    #[test]
    fn requires_visible_text() {
        for body in [
            json!([]),
            paragraph(json!([])),
            paragraph(json!([text("  ")])),
            paragraph(json!([text("\u{200B}\u{3164}")])),
        ] {
            assert_eq!(parse_error(body), CommentBodyError::Blank);
        }
    }

    #[test]
    fn rejects_unknown_types_and_fields() {
        let marked =
            |mark: Value| paragraph(json!([{ "type": "text", "text": "a", "marks": [mark] }]));
        for body in [
            json!("<p>html</p>"),
            json!({ "type": "paragraph", "content": [text("a")] }),
            json!([{ "type": "html", "content": [text("a")] }]),
            json!([{ "type": "paragraph", "id": "1", "content": [text("a")] }]),
            json!([{ "type": "paragraph" }]),
            json!([{ "type": "list", "items": [] }]),
            json!([{ "type": "list", "ordered": false, "items": [
                { "content": [text("a")], "items": [] }
            ] }]),
            paragraph(json!([{ "type": "image", "text": "a" }])),
            paragraph(json!([{ "type": "text", "text": "a", "style": "color:red" }])),
            paragraph(json!([{ "type": "text", "text": 1 }])),
            paragraph(json!([{ "type": "text", "text": "a", "marks": null }])),
            marked(json!({ "type": "underline" })),
            marked(json!({ "type": "strong", "onclick": "alert(1)" })),
            marked(json!({ "type": "link" })),
            marked(json!({ "type": "link", "href": "https://example.org", "target": "_blank" })),
        ] {
            assert_eq!(
                CommentBody::parse(body.clone()),
                Err(CommentBodyError::Malformed),
                "{body}"
            );
        }
    }

    #[test]
    fn rejects_control_and_spoofing_characters() {
        for input in ["a\nb", "a\tb", "a\u{0}", "a\u{202E}b", "a\u{2028}b"] {
            assert_eq!(
                parse_error(paragraph(json!([text(input)]))),
                CommentBodyError::DisallowedCharacter
            );
        }
    }

    #[test]
    fn rejects_unsafe_links() {
        for href in [
            "javascript:alert(1)",
            "JavaScript:alert(1)",
            "java\nscript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "mailto:jane@example.org",
            "ftp://example.org/",
            "/relative",
            "//example.org",
            "https://",
            "https://jane@example.org/",
            "https://jane:secret@example.org/",
            "https://:secret@example.org/",
            "https://example.org/a b",
            "https://example.org/\u{202E}",
            "",
        ] {
            assert_eq!(
                CommentBody::parse(link(href)),
                Err(CommentBodyError::InvalidLink),
                "{href}"
            );
        }
        let long = format!("https://example.org/{}", "a".repeat(MAX_HREF_CHARACTERS));
        assert_eq!(parse_error(link(&long)), CommentBodyError::InvalidLink);
    }

    #[test]
    fn stores_normalized_links() {
        assert_eq!(
            canonical(link("HTTPS:\\\\Example.org")),
            link("https://example.org/")
        );
    }

    #[test]
    fn allows_one_link_per_run() {
        let with_links = |first: &str, second: &str| {
            paragraph(json!([{ "type": "text", "text": "source", "marks": [
                { "type": "link", "href": first }, { "type": "link", "href": second }
            ] }]))
        };

        assert_eq!(
            canonical(with_links("https://example.org", "https://example.org/")),
            link("https://example.org/")
        );
        assert_eq!(
            parse_error(with_links("https://example.org", "https://example.com")),
            CommentBodyError::SeveralLinks
        );
    }

    #[test]
    fn enforces_the_limits_across_the_whole_body() {
        let blocks = |count: usize, characters: usize| {
            let block = json!({ "type": "paragraph", "content": [text(&"ä".repeat(characters))] });
            Value::from(vec![block; count])
        };
        assert!(CommentBody::parse(blocks(50, 100)).is_ok());
        assert_eq!(parse_error(blocks(50, 101)), CommentBodyError::TooLong);
        assert_eq!(parse_error(blocks(51, 1)), CommentBodyError::TooManyBlocks);

        let lists = |items: usize| {
            let list = json!({
                "type": "list", "ordered": false,
                "items": vec![json!({ "content": [text("a")] }); items]
            });
            json!([list, list])
        };
        assert!(CommentBody::parse(lists(50)).is_ok());
        assert_eq!(parse_error(lists(51)), CommentBodyError::TooManyListItems);

        let runs = |count: usize| paragraph(Value::from(vec![text("a"); count]));
        assert!(CommentBody::parse(runs(500)).is_ok());
        assert_eq!(parse_error(runs(501)), CommentBodyError::TooManyInlineRuns);
    }

    #[test]
    fn describes_lines_and_link_targets_as_plain_text() {
        let body = CommentBody::parse(json!([
            { "type": "paragraph", "content": [text("See "), {
                "type": "text", "text": "here",
                "marks": [{ "type": "link", "href": "https://example.org/a" }]
            }] },
            { "type": "list", "ordered": true, "items": [
                { "content": [text("one")] },
                { "content": [{
                    "type": "text", "text": "https://example.org/b",
                    "marks": [{ "type": "link", "href": "https://example.org/b" }]
                }] }
            ] }
        ]))
        .unwrap();

        assert_eq!(
            body.plain_text(),
            "See here <https://example.org/a>\none\nhttps://example.org/b"
        );
    }
}
