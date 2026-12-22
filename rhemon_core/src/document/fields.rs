// SPDX-License-Identifier: AGPL-3.0-only

use std::{fmt::Display, ops::RangeInclusive};

use serde::ser::SerializeMap;
use serde_json::{Map, Value};

use super::{DocumentError, ErrorCode, Id, limits::MAX_ALT_LENGTH};

pub(super) struct Object {
    fields: Map<String, Value>,
    code: ErrorCode,
    location: Option<Id>,
}

impl Object {
    pub(super) fn from_value(
        value: Value,
        code: ErrorCode,
        location: Option<Id>,
        description: &str,
    ) -> Result<Self, DocumentError> {
        match value {
            Value::Object(fields) => Ok(Self {
                fields,
                code,
                location,
            }),
            _ => Err(DocumentError::new(
                code,
                location,
                format!("{description} must be an object"),
            )),
        }
    }

    pub(super) fn location(&self) -> Option<Id> {
        self.location
    }

    pub(super) fn set_location(&mut self, location: Id) {
        self.location = Some(location);
    }

    pub(super) fn set_code(&mut self, code: ErrorCode) {
        self.code = code;
    }

    pub(super) fn error(&self, message: impl Into<String>) -> DocumentError {
        DocumentError::new(self.code, self.location, message)
    }

    pub(super) fn limit_error(&self, message: impl Into<String>) -> DocumentError {
        DocumentError::new(ErrorCode::LimitExceeded, self.location, message)
    }

    pub(super) fn entry(&self, value: Value, description: &str) -> Result<Self, DocumentError> {
        Self::from_value(value, self.code, self.location, description)
    }

    pub(super) fn nested(&mut self, key: &str) -> Result<Option<Self>, DocumentError> {
        self.take(key)
            .map(|value| self.entry(value, &format!("field `{key}`")))
            .transpose()
    }

    pub(super) fn required_nested(&mut self, key: &str) -> Result<Self, DocumentError> {
        let value = self.required(key)?;
        self.entry(value, &format!("field `{key}`"))
    }

    pub(super) fn contains(&self, key: &str) -> bool {
        self.fields.contains_key(key)
    }

    pub(super) fn has_fields(&self) -> bool {
        !self.fields.is_empty()
    }

    pub(super) fn take(&mut self, key: &str) -> Option<Value> {
        self.fields.remove(key)
    }

    pub(super) fn required(&mut self, key: &str) -> Result<Value, DocumentError> {
        self.take(key)
            .ok_or_else(|| self.error(format!("field `{key}` is required")))
    }

    pub(super) fn string(&mut self, key: &str) -> Result<String, DocumentError> {
        let value = self.required(key)?;
        self.expect(key, value, "a string", into_string)
    }

    pub(super) fn optional_string(&mut self, key: &str) -> Result<Option<String>, DocumentError> {
        self.take(key)
            .map(|value| self.expect(key, value, "a string", into_string))
            .transpose()
    }

    pub(super) fn bool(&mut self, key: &str) -> Result<bool, DocumentError> {
        let value = self.required(key)?;
        self.expect(key, value, "a boolean", |value| value.as_bool())
    }

    pub(super) fn optional_bool(&mut self, key: &str) -> Result<Option<bool>, DocumentError> {
        self.take(key)
            .map(|value| self.expect(key, value, "a boolean", |value| value.as_bool()))
            .transpose()
    }

    pub(super) fn number(&mut self, key: &str) -> Result<f64, DocumentError> {
        let value = self.required(key)?;
        self.expect(key, value, "a number", |value| value.as_f64())
    }

    pub(super) fn optional_number(&mut self, key: &str) -> Result<Option<f64>, DocumentError> {
        self.take(key)
            .map(|value| self.expect(key, value, "a number", |value| value.as_f64()))
            .transpose()
    }

    pub(super) fn integer(&mut self, key: &str) -> Result<i64, DocumentError> {
        let value = self.required(key)?;
        self.expect(key, value, "an integer", |value| value.as_i64())
    }

    pub(super) fn number_in(
        &mut self,
        key: &str,
        range: &RangeInclusive<f64>,
    ) -> Result<f64, DocumentError> {
        let number = self.number(key)?;
        self.ensure_in_range(key, number, range)
    }

    pub(super) fn optional_number_in(
        &mut self,
        key: &str,
        range: &RangeInclusive<f64>,
    ) -> Result<Option<f64>, DocumentError> {
        self.optional_number(key)?
            .map(|number| self.ensure_in_range(key, number, range))
            .transpose()
    }

    pub(super) fn positive_number(&mut self, key: &str, max: f64) -> Result<f64, DocumentError> {
        let number = self.number(key)?;
        self.ensure_positive(key, number, max)
    }

    pub(super) fn optional_positive_number(
        &mut self,
        key: &str,
        max: f64,
    ) -> Result<Option<f64>, DocumentError> {
        self.optional_number(key)?
            .map(|number| self.ensure_positive(key, number, max))
            .transpose()
    }

    pub(super) fn optional_integer_in<T: TryFrom<i64> + PartialOrd + Display>(
        &mut self,
        key: &str,
        range: &RangeInclusive<T>,
    ) -> Result<Option<T>, DocumentError> {
        if !self.contains(key) {
            return Ok(None);
        }
        T::try_from(self.integer(key)?)
            .ok()
            .filter(|integer| range.contains(integer))
            .map(Some)
            .ok_or_else(|| self.range_error(key, range))
    }

    pub(super) fn choice<T: Copy>(
        &mut self,
        key: &str,
        choices: &[(&str, T)],
    ) -> Result<T, DocumentError> {
        let name = self.string(key)?;
        self.ensure_choice(key, &name, choices)
    }

    pub(super) fn optional_choice<T: Copy>(
        &mut self,
        key: &str,
        choices: &[(&str, T)],
    ) -> Result<Option<T>, DocumentError> {
        self.optional_string(key)?
            .map(|name| self.ensure_choice(key, &name, choices))
            .transpose()
    }

    pub(super) fn ensure_max_entries(
        &self,
        key: &str,
        count: usize,
        max: usize,
    ) -> Result<(), DocumentError> {
        if count > max {
            return Err(self.limit_error(format!("`{key}` must not have more than {max} entries")));
        }
        Ok(())
    }

    pub(super) fn array(&mut self, key: &str) -> Result<Vec<Value>, DocumentError> {
        let value = self.required(key)?;
        self.expect(key, value, "an array", into_array)
    }

    pub(super) fn optional_array(
        &mut self,
        key: &str,
    ) -> Result<Option<Vec<Value>>, DocumentError> {
        self.take(key)
            .map(|value| self.expect(key, value, "an array", into_array))
            .transpose()
    }

    pub(super) fn object(&mut self, key: &str) -> Result<Map<String, Value>, DocumentError> {
        let value = self.required(key)?;
        self.expect(key, value, "an object", into_object)
    }

    pub(super) fn id(&mut self, key: &str) -> Result<Id, DocumentError> {
        let value = self.required(key)?;
        Id::from_json(&value).ok_or_else(|| {
            DocumentError::new(
                ErrorCode::InvalidId,
                self.location,
                format!("field `{key}` must be a lowercase hyphenated UUID"),
            )
        })
    }

    pub(super) fn into_fields(self) -> Map<String, Value> {
        if self.fields.is_empty() {
            return Map::new();
        }
        self.fields
    }

    fn ensure_in_range(
        &self,
        key: &str,
        number: f64,
        range: &RangeInclusive<f64>,
    ) -> Result<f64, DocumentError> {
        if range.contains(&number) {
            return Ok(number);
        }
        Err(self.range_error(key, range))
    }

    fn range_error(&self, key: &str, range: &RangeInclusive<impl Display>) -> DocumentError {
        self.error(format!(
            "`{key}` must be between {} and {}",
            range.start(),
            range.end()
        ))
    }

    fn ensure_positive(&self, key: &str, number: f64, max: f64) -> Result<f64, DocumentError> {
        if number > 0.0 && number <= max {
            return Ok(number);
        }
        Err(self.error(format!("`{key}` must be greater than 0 and at most {max}")))
    }

    fn ensure_choice<T: Copy>(
        &self,
        key: &str,
        name: &str,
        choices: &[(&str, T)],
    ) -> Result<T, DocumentError> {
        choices
            .iter()
            .find(|(choice, _)| *choice == name)
            .map(|(_, value)| *value)
            .ok_or_else(|| {
                let names: Vec<&str> = choices.iter().map(|(choice, _)| *choice).collect();
                self.error(format!("`{key}` must be one of: {}", names.join(", ")))
            })
    }

    fn expect<T>(
        &self,
        key: &str,
        value: Value,
        expected: &str,
        convert: impl FnOnce(Value) -> Option<T>,
    ) -> Result<T, DocumentError> {
        convert(value).ok_or_else(|| self.error(format!("field `{key}` must be {expected}")))
    }
}

pub(super) fn serialize_fields<M: SerializeMap>(
    map: &mut M,
    fields: &Map<String, Value>,
) -> Result<(), M::Error> {
    fields
        .iter()
        .try_for_each(|(key, value)| map.serialize_entry(key, value))
}

const INVISIBLE_CHARACTERS: &[char] = &[
    '\u{115F}', '\u{1160}', '\u{200B}', '\u{200C}', '\u{200D}', '\u{2060}', '\u{2800}', '\u{3164}',
    '\u{FEFF}', '\u{FFA0}',
];

fn has_visible_character(text: &str) -> bool {
    text.chars()
        .any(|character| !character.is_whitespace() && !INVISIBLE_CHARACTERS.contains(&character))
}

fn is_spoofing_character(character: char) -> bool {
    matches!(
        character,
        '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{2028}' | '\u{2029}'
    )
}

pub(super) fn validate_name(
    name: &str,
    max_length: usize,
    object: &Object,
) -> Result<(), DocumentError> {
    if !has_visible_character(name) {
        return Err(object.error("names must contain visible text"));
    }
    if name.chars().any(is_spoofing_character) {
        return Err(object.error(
            "names must not contain line separators or bidirectional formatting characters",
        ));
    }
    validate_text(name, max_length, object)
}

pub(super) fn validate_text(
    text: &str,
    max_length: usize,
    object: &Object,
) -> Result<(), DocumentError> {
    if text.chars().any(char::is_control) {
        return Err(object.error("text must not contain control characters"));
    }
    validate_length(text, max_length, object)
}

pub(super) fn validate_multiline_text(
    text: &str,
    max_length: usize,
    object: &Object,
) -> Result<(), DocumentError> {
    if text
        .chars()
        .any(|character| character.is_control() && character != '\n')
    {
        return Err(object.error("text must not contain control characters except line breaks"));
    }
    validate_length(text, max_length, object)
}

fn validate_length(text: &str, max_length: usize, object: &Object) -> Result<(), DocumentError> {
    if text.chars().count() > max_length {
        return Err(object.limit_error(format!(
            "text must not be longer than {max_length} characters"
        )));
    }
    Ok(())
}

pub(super) fn parse_optional_alt(object: &mut Object) -> Result<String, DocumentError> {
    let alt = object.optional_string("alt")?.unwrap_or_default();
    if !alt.is_empty() && alt.trim().is_empty() {
        return Err(object.error("alternative text must not consist only of whitespace"));
    }
    validate_text(&alt, MAX_ALT_LENGTH, object)?;
    Ok(alt)
}

fn into_string(value: Value) -> Option<String> {
    match value {
        Value::String(string) => Some(string),
        _ => None,
    }
}

fn into_array(value: Value) -> Option<Vec<Value>> {
    match value {
        Value::Array(array) => Some(array),
        _ => None,
    }
}

fn into_object(value: Value) -> Option<Map<String, Value>> {
    match value {
        Value::Object(object) => Some(object),
        _ => None,
    }
}
