// SPDX-License-Identifier: AGPL-3.0-only

use serde::ser::SerializeMap;
use serde_json::{Map, Value};

use super::{DocumentError, ErrorCode, Id};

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

pub(super) fn validate_text(
    text: &str,
    max_length: usize,
    object: &Object,
) -> Result<(), DocumentError> {
    if text.chars().any(char::is_control) {
        return Err(object.error("text must not contain control characters"));
    }
    if text.chars().count() > max_length {
        return Err(DocumentError::new(
            ErrorCode::LimitExceeded,
            object.location(),
            format!("text must not be longer than {max_length} characters"),
        ));
    }
    Ok(())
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
