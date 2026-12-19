// SPDX-License-Identifier: AGPL-3.0-only

use std::{collections::BTreeMap, io};

use serde::Serialize;
use serde_json::{Map, Value};

use super::{
    DocumentError, ErrorCode, Id,
    fields::Object,
    limits::{MAX_CSL_ITEM_BYTES, MAX_SOURCES},
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Source {
    pub csl: Map<String, Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

pub(super) fn parse_sources(value: Value) -> Result<BTreeMap<Id, Source>, DocumentError> {
    let Value::Object(entries) = value else {
        return Err(DocumentError::new(
            ErrorCode::InvalidSource,
            None,
            "`sources` must be an object",
        ));
    };
    if entries.len() > MAX_SOURCES {
        return Err(DocumentError::new(
            ErrorCode::LimitExceeded,
            None,
            format!("a document must not contain more than {MAX_SOURCES} sources"),
        ));
    }
    entries
        .into_iter()
        .map(|(key, value)| {
            let id = key.parse::<Id>()?;
            Ok((id, parse_source(value, id)?))
        })
        .collect()
}

fn parse_source(value: Value, id: Id) -> Result<Source, DocumentError> {
    let mut object = Object::from_value(value, ErrorCode::InvalidSource, Some(id), "a source")?;
    let csl = object.object("csl")?;
    if !matches!(csl.get("type"), Some(Value::String(_))) {
        return Err(object.error("CSL items must have a string `type`"));
    }
    if !matches!(csl.get("title"), Some(Value::String(title)) if !title.trim().is_empty()) {
        return Err(object.error("CSL items must have a non-blank string `title`"));
    }
    let size = serialized_size(&csl)
        .map_err(|_| object.error("CSL items must be serializable as JSON"))?;
    if size > MAX_CSL_ITEM_BYTES {
        return Err(DocumentError::new(
            ErrorCode::LimitExceeded,
            Some(id),
            format!("CSL items must not be larger than {MAX_CSL_ITEM_BYTES} bytes"),
        ));
    }
    Ok(Source {
        csl,
        extra: object.into_fields(),
    })
}

fn serialized_size(value: &impl Serialize) -> Result<usize, serde_json::Error> {
    let mut counter = ByteCounter(0);
    serde_json::to_writer(&mut counter, value)?;
    Ok(counter.0)
}

struct ByteCounter(usize);

impl io::Write for ByteCounter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.0 += buffer.len();
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
