// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::HashSet;

use serde::{Serialize, Serializer, ser::SerializeMap};
use serde_json::{Map, Value};
use url::Url;

use super::{
    DocumentError, ErrorCode, Id,
    context::Context,
    fields::{Object, parse_optional_alt, serialize_fields, validate_text},
    limits::{
        MAX_HREF_LENGTH, MAX_INLINE_ELEMENTS, MAX_INLINE_MATH_LENGTH, MAX_LOCATOR_LENGTH,
        MAX_MARKS_PER_RUN, MAX_TEXT_RUN_LENGTH,
    },
};

#[derive(Debug, Clone, PartialEq)]
pub struct Inline {
    pub kind: InlineKind,
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InlineKind {
    Text {
        text: String,
        marks: Vec<Mark>,
    },
    Citation {
        id: Id,
        sources: Vec<Id>,
        locator: Option<String>,
    },
    Math {
        tex: String,
        alt: String,
    },
    Redaction,
    Unknown {
        inline_type: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub kind: MarkKind,
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkKind {
    Emphasis,
    Strong,
    Code,
    Subscript,
    Superscript,
    Link { href: String },
    Unknown { mark_type: String },
}

impl InlineKind {
    pub fn type_name(&self) -> &str {
        match self {
            Self::Text { .. } => "text",
            Self::Citation { .. } => "citation",
            Self::Math { .. } => "math",
            Self::Redaction => "redaction",
            Self::Unknown { inline_type } => inline_type,
        }
    }
}

impl MarkKind {
    pub fn type_name(&self) -> &str {
        match self {
            Self::Emphasis => "emphasis",
            Self::Strong => "strong",
            Self::Code => "code",
            Self::Subscript => "subscript",
            Self::Superscript => "superscript",
            Self::Link { .. } => "link",
            Self::Unknown { mark_type } => mark_type,
        }
    }
}

impl Serialize for Inline {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("type", self.kind.type_name())?;
        match &self.kind {
            InlineKind::Text { text, marks } => {
                map.serialize_entry("text", text)?;
                if !marks.is_empty() {
                    map.serialize_entry("marks", marks)?;
                }
            }
            InlineKind::Citation {
                id,
                sources,
                locator,
            } => {
                map.serialize_entry("id", id)?;
                map.serialize_entry("sources", sources)?;
                if let Some(locator) = locator {
                    map.serialize_entry("locator", locator)?;
                }
            }
            InlineKind::Math { tex, alt } => {
                map.serialize_entry("tex", tex)?;
                if !alt.is_empty() {
                    map.serialize_entry("alt", alt)?;
                }
            }
            InlineKind::Redaction | InlineKind::Unknown { .. } => {}
        }
        serialize_fields(&mut map, &self.extra)?;
        map.end()
    }
}

impl Serialize for Mark {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("type", self.kind.type_name())?;
        if let MarkKind::Link { href } = &self.kind {
            map.serialize_entry("href", href)?;
        }
        serialize_fields(&mut map, &self.extra)?;
        map.end()
    }
}

pub(super) fn parse_content(
    values: Vec<Value>,
    location: Id,
    context: &mut Context,
) -> Result<Vec<Inline>, DocumentError> {
    if values.len() > MAX_INLINE_ELEMENTS {
        return Err(DocumentError::new(
            ErrorCode::LimitExceeded,
            Some(location),
            format!("content must not contain more than {MAX_INLINE_ELEMENTS} inline elements"),
        ));
    }
    values
        .into_iter()
        .map(|value| parse_inline(value, location, context))
        .collect()
}

pub(super) fn parse_caption(
    object: &mut Object,
    location: Id,
    context: &mut Context,
) -> Result<Option<Vec<Inline>>, DocumentError> {
    parse_optional_content(object, "caption", location, context)
}

pub(super) fn parse_optional_content(
    object: &mut Object,
    key: &str,
    location: Id,
    context: &mut Context,
) -> Result<Option<Vec<Inline>>, DocumentError> {
    object
        .optional_array(key)?
        .filter(|content| !content.is_empty())
        .map(|content| parse_content(content, location, context))
        .transpose()
}

pub(super) fn has_visible_text(content: &[Inline]) -> bool {
    content.iter().any(|inline| match &inline.kind {
        InlineKind::Text { text, .. } => text.chars().any(|character| !character.is_whitespace()),
        InlineKind::Math { .. } | InlineKind::Redaction => true,
        InlineKind::Citation { .. } | InlineKind::Unknown { .. } => false,
    })
}

fn parse_inline(
    value: Value,
    location: Id,
    context: &mut Context,
) -> Result<Inline, DocumentError> {
    let mut object = Object::from_value(
        value,
        ErrorCode::InvalidText,
        Some(location),
        "an inline element",
    )?;
    let inline_type = object.string("type")?;
    let kind = match inline_type.as_str() {
        "text" => parse_text_run(&mut object)?,
        "citation" => parse_citation(&mut object, context)?,
        "math" => parse_math(&mut object)?,
        "redaction" => parse_redaction(&object)?,
        _ => InlineKind::Unknown { inline_type },
    };
    Ok(Inline {
        kind,
        extra: object.into_fields(),
    })
}

fn parse_text_run(object: &mut Object) -> Result<InlineKind, DocumentError> {
    let text = object.string("text")?;
    if text.is_empty() {
        return Err(object.error("text runs must not be empty"));
    }
    validate_text(&text, MAX_TEXT_RUN_LENGTH, object)?;
    let marks = object.optional_array("marks")?.unwrap_or_default();
    let marks = parse_marks(marks, object.location())?;
    Ok(InlineKind::Text { text, marks })
}

fn parse_math(object: &mut Object) -> Result<InlineKind, DocumentError> {
    object.set_code(ErrorCode::InvalidFormula);
    let tex = object.string("tex")?;
    if tex.trim().is_empty() {
        return Err(object.error("formulas in text must not be blank"));
    }
    validate_text(&tex, MAX_INLINE_MATH_LENGTH, object)?;
    let alt = parse_optional_alt(object)?;
    Ok(InlineKind::Math { tex, alt })
}

fn parse_redaction(object: &Object) -> Result<InlineKind, DocumentError> {
    if object.has_fields() {
        return Err(object.error("redaction inlines must not have other fields"));
    }
    Ok(InlineKind::Redaction)
}

fn parse_citation(object: &mut Object, context: &mut Context) -> Result<InlineKind, DocumentError> {
    object.set_code(ErrorCode::InvalidCitation);
    let id = context.take_element_id(object)?;
    let values = object.array("sources")?;
    if values.is_empty() {
        return Err(object.error("citations must reference at least one source"));
    }
    let mut seen = HashSet::with_capacity(values.len());
    let mut sources = Vec::with_capacity(values.len());
    for value in &values {
        let source = Id::from_json(value).ok_or_else(|| {
            DocumentError::new(
                ErrorCode::InvalidId,
                Some(id),
                "citation sources must be lowercase hyphenated UUIDs",
            )
        })?;
        context.ensure_source(source, id)?;
        if !seen.insert(source) {
            return Err(object.error("citations must not reference a source twice"));
        }
        sources.push(source);
    }
    let locator = object.optional_string("locator")?;
    if let Some(locator) = &locator {
        if locator.trim().is_empty() {
            return Err(object.error("locators must not be blank"));
        }
        validate_text(locator, MAX_LOCATOR_LENGTH, object)?;
    }
    Ok(InlineKind::Citation {
        id,
        sources,
        locator,
    })
}

fn parse_marks(values: Vec<Value>, location: Option<Id>) -> Result<Vec<Mark>, DocumentError> {
    if values.len() > MAX_MARKS_PER_RUN {
        return Err(DocumentError::new(
            ErrorCode::LimitExceeded,
            location,
            format!("a text run must not have more than {MAX_MARKS_PER_RUN} marks"),
        ));
    }
    let marks = values
        .into_iter()
        .map(|value| parse_mark(value, location))
        .collect::<Result<Vec<_>, _>>()?;
    for (index, mark) in marks.iter().enumerate() {
        let type_name = mark.kind.type_name();
        if marks[..index]
            .iter()
            .any(|earlier| earlier.kind.type_name() == type_name)
        {
            return Err(DocumentError::new(
                ErrorCode::InvalidMark,
                location,
                "a text run must not repeat a mark type",
            ));
        }
    }
    Ok(marks)
}

fn parse_mark(value: Value, location: Option<Id>) -> Result<Mark, DocumentError> {
    let mut object = Object::from_value(value, ErrorCode::InvalidMark, location, "a mark")?;
    let mark_type = object.string("type")?;
    let kind = match mark_type.as_str() {
        "emphasis" => MarkKind::Emphasis,
        "strong" => MarkKind::Strong,
        "code" => MarkKind::Code,
        "subscript" => MarkKind::Subscript,
        "superscript" => MarkKind::Superscript,
        "link" => MarkKind::Link {
            href: parse_href(&mut object)?,
        },
        _ => MarkKind::Unknown { mark_type },
    };
    Ok(Mark {
        kind,
        extra: object.into_fields(),
    })
}

fn parse_href(object: &mut Object) -> Result<String, DocumentError> {
    let href = object.string("href")?;
    if href.chars().count() > MAX_HREF_LENGTH {
        return Err(DocumentError::new(
            ErrorCode::LimitExceeded,
            object.location(),
            format!("links must not be longer than {MAX_HREF_LENGTH} characters"),
        ));
    }
    if !is_allowed_href(&href) {
        return Err(DocumentError::new(
            ErrorCode::InvalidLink,
            object.location(),
            "links must be absolute http, https or mailto URLs",
        ));
    }
    Ok(href)
}

fn is_allowed_href(href: &str) -> bool {
    if href
        .chars()
        .any(|character| character.is_control() || character.is_whitespace())
    {
        return false;
    }
    let Ok(url) = Url::parse(href) else {
        return false;
    };
    match url.scheme() {
        "http" | "https" => url.host().is_some(),
        "mailto" => !url.path().is_empty(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_http_https_and_mailto_links() {
        for href in [
            "https://example.org",
            "http://example.org/path?query=1#fragment",
            "HTTPS://EXAMPLE.ORG",
            "https://例え.jp/",
            "mailto:editor@example.org",
            "mailto:editor@example.org?subject=Hello%20there",
        ] {
            assert!(is_allowed_href(href), "{href}");
        }
    }

    #[test]
    fn rejects_other_schemes_and_relative_links() {
        for href in [
            "javascript:alert(1)",
            "JavaScript:alert(1)",
            "java\nscript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "vbscript:msgbox",
            "file:///etc/passwd",
            "ftp://example.org",
            "/wiki/Rhemon",
            "//example.org",
            "example.org",
            "#section",
            "https://",
            "mailto:",
            " https://example.org",
            "https://example.org/a b",
            "",
        ] {
            assert!(!is_allowed_href(href), "{href:?}");
        }
    }
}
