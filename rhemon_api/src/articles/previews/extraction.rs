// SPDX-License-Identifier: AGPL-3.0-only

use rhemon_core::document::{
    BlockKind, Crop, Document, FigureFit, Id, Inline, InlineKind, NodeKind,
};
use unicode_segmentation::UnicodeSegmentation;

pub(super) const MAX_EXCERPT_GRAPHEMES: usize = 200;
const MAX_EXCERPT_CHARACTERS: usize = 1000;
const COLLECTED_CHARACTERS: usize = 2 * MAX_EXCERPT_CHARACTERS;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PreviewContent {
    pub(super) excerpt: Option<Excerpt>,
    pub(super) image: Option<PreviewFigure>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::articles) struct Excerpt {
    pub(in crate::articles) text: String,
    pub(in crate::articles) truncated: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct PreviewFigure {
    pub(super) media: Id,
    pub(super) alt: String,
    pub(super) crop: Option<Crop>,
    pub(super) fit: Option<FigureFit>,
}

impl PreviewContent {
    pub(crate) fn from_document(document: &Document) -> Self {
        let mut paragraph = None;
        let mut quote = None;
        let mut image = None;
        for (_, node) in document.reading_order() {
            match &node.kind {
                NodeKind::Text { blocks } if paragraph.is_none() => {
                    for block in blocks {
                        match &block.kind {
                            BlockKind::Paragraph { content, .. } if paragraph.is_none() => {
                                paragraph = readable_text(content);
                            }
                            BlockKind::Quote { content, .. } if quote.is_none() => {
                                quote = readable_text(content);
                            }
                            _ => {}
                        }
                    }
                }
                NodeKind::Figure {
                    media,
                    alt,
                    decorative,
                    crop,
                    fit,
                    ..
                } if image.is_none() && crop.as_ref().is_none_or(|crop| crop.extra.is_empty()) => {
                    image = Some(PreviewFigure {
                        media: *media,
                        alt: if *decorative {
                            String::new()
                        } else {
                            alt.clone()
                        },
                        crop: crop.clone(),
                        fit: *fit,
                    });
                }
                _ => {}
            }
            if paragraph.is_some() && image.is_some() {
                break;
            }
        }
        Self {
            excerpt: paragraph.or(quote).map(|text| shorten(&text)),
            image,
        }
    }
}

fn readable_text(content: &[Inline]) -> Option<String> {
    let characters = content
        .iter()
        .filter_map(|inline| match &inline.kind {
            InlineKind::Text { text, .. } => Some(text.as_str()),
            InlineKind::Math { alt, .. } if !alt.is_empty() => Some(alt.as_str()),
            InlineKind::Redaction => Some(" "),
            InlineKind::Math { .. } | InlineKind::Citation { .. } | InlineKind::Unknown { .. } => {
                None
            }
        })
        .flat_map(str::chars);
    let mut collapsed = String::new();
    let mut collected = 0;
    let mut separated = false;
    for character in characters {
        if character.is_whitespace() {
            separated = !collapsed.is_empty();
            continue;
        }
        if separated {
            collapsed.push(' ');
            collected += 1;
            separated = false;
        }
        collapsed.push(character);
        collected += 1;
        if collected >= COLLECTED_CHARACTERS {
            break;
        }
    }
    (!collapsed.is_empty()).then_some(collapsed)
}

pub(in crate::articles) fn shorten(text: &str) -> Excerpt {
    let grapheme_limit = text
        .grapheme_indices(true)
        .nth(MAX_EXCERPT_GRAPHEMES)
        .map(|(index, _)| index);
    let character_limit = text
        .char_indices()
        .nth(MAX_EXCERPT_CHARACTERS)
        .map(|(index, _)| index);
    let Some(limit) = [grapheme_limit, character_limit]
        .into_iter()
        .flatten()
        .min()
    else {
        return Excerpt {
            text: text.to_owned(),
            truncated: false,
        };
    };
    let cut = word_boundary_before(text, limit).unwrap_or(limit);
    Excerpt {
        text: text[..cut].trim_end().to_owned(),
        truncated: true,
    }
}

fn word_boundary_before(text: &str, limit: usize) -> Option<usize> {
    text[..limit]
        .rfind(char::is_whitespace)
        .filter(|position| *position >= limit / 2)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    const ARTICLE: &str = "00000000-0000-7000-8000-000000000001";
    const TITLE: &str = "00000000-0000-7000-8000-000000000002";
    const FIRST: &str = "00000000-0000-7000-8000-000000000003";
    const SECOND: &str = "00000000-0000-7000-8000-000000000004";
    const THIRD: &str = "00000000-0000-7000-8000-000000000005";
    const BLOCK: &str = "00000000-0000-7000-8000-000000000006";
    const OTHER_BLOCK: &str = "00000000-0000-7000-8000-000000000007";
    const MEDIA: &str = "00000000-0000-7000-8000-000000000008";
    const OTHER_MEDIA: &str = "00000000-0000-7000-8000-000000000009";
    const SOURCE: &str = "00000000-0000-7000-8000-00000000000a";
    const CITATION: &str = "00000000-0000-7000-8000-00000000000b";

    fn document(children: &[(&str, Value)]) -> Document {
        let mut nodes = serde_json::Map::new();
        let mut ids = vec![json!(TITLE)];
        nodes.insert(
            ARTICLE.to_owned(),
            json!({ "type": "article", "children": [] }),
        );
        nodes.insert(
            TITLE.to_owned(),
            json!({ "type": "heading", "content": [{ "type": "text", "text": "Title" }] }),
        );
        for (id, node) in children {
            ids.push(json!(id));
            nodes.insert((*id).to_owned(), node.clone());
        }
        nodes[ARTICLE]["children"] = Value::Array(ids);
        Document::from_value(json!({
            "schema": 1,
            "root": ARTICLE,
            "nodes": nodes,
            "sources": { SOURCE: { "csl": { "type": "book", "title": "Rivers" } } }
        }))
        .unwrap()
    }

    fn paragraph(block: &str, content: Value) -> Value {
        json!({
            "type": "text",
            "blocks": [{ "type": "paragraph", "id": block, "content": content }]
        })
    }

    fn text(value: &str) -> Value {
        json!([{ "type": "text", "text": value }])
    }

    fn figure(media: &str, extra: Value) -> Value {
        let mut figure = json!({ "type": "figure", "media": media, "alt": "A map" });
        for (key, value) in extra.as_object().unwrap() {
            figure[key] = value.clone();
        }
        figure
    }

    #[test]
    fn takes_the_first_paragraph_and_figure_in_reading_order() {
        let preview = PreviewContent::from_document(&document(&[
            (FIRST, figure(MEDIA, json!({}))),
            (SECOND, paragraph(BLOCK, text("  First   paragraph.  "))),
            (THIRD, paragraph(OTHER_BLOCK, text("Second paragraph."))),
        ]));

        assert_eq!(
            preview.excerpt,
            Some(Excerpt {
                text: "First paragraph.".to_owned(),
                truncated: false
            })
        );
        let image = preview.image.unwrap();
        assert_eq!(image.media.to_string(), MEDIA);
        assert_eq!(image.alt, "A map");
        assert_eq!((image.crop, image.fit), (None, None));
    }

    #[test]
    fn skips_citations_redactions_and_unlabelled_formulas() {
        let content = json!([
            { "type": "text", "text": "Rivers " },
            { "type": "citation", "id": CITATION, "sources": [SOURCE] },
            { "type": "redaction" },
            { "type": "math", "tex": "x^2" },
            { "type": "math", "tex": "y", "alt": "y squared" },
            { "type": "text", "text": " flow." }
        ]);
        let preview =
            PreviewContent::from_document(&document(&[(FIRST, paragraph(BLOCK, content))]));

        assert_eq!(preview.excerpt.unwrap().text, "Rivers y squared flow.");
    }

    #[test]
    fn falls_back_to_a_quote_and_ignores_headings_and_lists() {
        let quote = json!({
            "type": "text",
            "blocks": [
                { "type": "list", "id": BLOCK, "ordered": false,
                  "items": [{ "id": OTHER_BLOCK, "content": text("Item") }] },
                { "type": "quote", "id": SECOND, "content": text("Quoted."),
                  "attribution": text("Someone") }
            ]
        });
        let preview = PreviewContent::from_document(&document(&[(FIRST, quote)]));

        assert_eq!(preview.excerpt.unwrap().text, "Quoted.");
        assert_eq!(preview.image, None);
    }

    #[test]
    fn has_no_excerpt_without_body_text() {
        let preview = PreviewContent::from_document(&document(&[
            (FIRST, paragraph(BLOCK, text("   "))),
            (
                SECOND,
                figure(MEDIA, json!({ "decorative": true, "alt": "" })),
            ),
        ]));

        assert_eq!(preview.excerpt, None);
        assert_eq!(preview.image.unwrap().alt, "");
    }

    #[test]
    fn keeps_crop_and_fit_and_skips_crops_it_cannot_render() {
        let crop = json!({ "x": 0.1, "y": 0.2, "width": 0.5, "height": 0.25 });
        let unknown_crop =
            json!({ "x": 0, "y": 0, "width": 0.5, "height": 0.5, "shape": "circle" });
        let preview = PreviewContent::from_document(&document(&[
            (FIRST, figure(MEDIA, json!({ "crop": unknown_crop }))),
            (
                SECOND,
                figure(OTHER_MEDIA, json!({ "crop": crop, "fit": "contain" })),
            ),
        ]));

        let image = preview.image.unwrap();
        assert_eq!(image.media.to_string(), OTHER_MEDIA);
        let crop = image.crop.unwrap();
        assert_eq!(
            (crop.x, crop.y, crop.width, crop.height),
            (0.1, 0.2, 0.5, 0.25)
        );
        assert_eq!(image.fit, Some(FigureFit::Contain));
    }

    #[test]
    fn shortens_at_a_word_boundary() {
        let long = "word ".repeat(60);
        let excerpt = shorten(long.trim_end());

        assert!(excerpt.truncated);
        assert!(excerpt.text.ends_with("word"));
        assert!(excerpt.text.graphemes(true).count() <= MAX_EXCERPT_GRAPHEMES);
        assert_eq!(excerpt.text, "word ".repeat(40).trim_end());
    }

    #[test]
    fn shortens_text_without_spaces_by_graphemes() {
        let cjk = "漢字".repeat(150);
        let excerpt = shorten(&cjk);
        assert!(excerpt.truncated);
        assert_eq!(excerpt.text.chars().count(), MAX_EXCERPT_GRAPHEMES);

        let flags = "🇩🇪".repeat(250);
        let excerpt = shorten(&flags);
        assert_eq!(excerpt.text.graphemes(true).count(), MAX_EXCERPT_GRAPHEMES);
        assert!(excerpt.text.chars().count() == 2 * MAX_EXCERPT_GRAPHEMES);

        let word = "a".repeat(300);
        assert_eq!(shorten(&word).text.len(), MAX_EXCERPT_GRAPHEMES);
    }

    #[test]
    fn bounds_graphemes_made_of_many_combining_marks() {
        let stacked = format!("a{}", "\u{301}".repeat(2000));
        let excerpt = shorten(&stacked);
        assert!(excerpt.truncated);
        assert_eq!(excerpt.text.chars().count(), MAX_EXCERPT_CHARACTERS);

        let words = format!("{} b", "e\u{301}\u{302}\u{303}".repeat(300));
        let excerpt = shorten(&words);
        assert!(excerpt.truncated);
        assert!(excerpt.text.chars().count() <= MAX_EXCERPT_CHARACTERS);
        assert!(excerpt.text.graphemes(true).count() <= MAX_EXCERPT_GRAPHEMES);
    }

    #[test]
    fn collects_only_the_beginning_of_long_paragraphs() {
        let run = |text: &str| Inline {
            kind: InlineKind::Text {
                text: text.to_owned(),
                marks: Vec::new(),
            },
            extra: serde_json::Map::new(),
        };
        let collapsed = readable_text(&[run("  river "), run(" delta\t"), run("lake")]);
        assert_eq!(collapsed.as_deref(), Some("river delta lake"));

        let redaction = Inline {
            kind: InlineKind::Redaction,
            extra: serde_json::Map::new(),
        };
        let separated = readable_text(&[
            redaction.clone(),
            run("Contact"),
            redaction.clone(),
            run("today"),
            redaction.clone(),
        ]);
        assert_eq!(separated.as_deref(), Some("Contact today"));
        assert_eq!(readable_text(&[redaction]), None);

        let long = readable_text(&[run(&"word ".repeat(10_000))]).unwrap();
        assert!((COLLECTED_CHARACTERS..=COLLECTED_CHARACTERS + 1).contains(&long.chars().count()));
        assert!(shorten(&long).truncated);
    }

    #[test]
    fn keeps_short_text_whole() {
        let excerpt = shorten("Kurz und gut.");
        assert_eq!(
            excerpt,
            Excerpt {
                text: "Kurz und gut.".to_owned(),
                truncated: false
            }
        );
        let exact = "x".repeat(MAX_EXCERPT_GRAPHEMES);
        assert!(!shorten(&exact).truncated);
    }
}
