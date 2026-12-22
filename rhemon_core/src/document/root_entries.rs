// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::Value;

use super::{
    DocumentError, ErrorCode, Id, fields::Object, palette::PALETTE_FIELD,
    style_presets::STYLE_PRESETS_FIELD,
};

pub(super) fn take_root_entries(
    object: &mut Object,
    field: &str,
    max_entries: usize,
    node: Id,
) -> Result<Vec<Value>, DocumentError> {
    let Some(values) = object.take(field) else {
        return Ok(Vec::new());
    };
    let Value::Array(values) = values else {
        return Err(invalid_style(node, format!("`{field}` must be an array")));
    };
    if values.len() > max_entries {
        return Err(DocumentError::new(
            ErrorCode::LimitExceeded,
            Some(node),
            format!("`{field}` must not have more than {max_entries} entries"),
        ));
    }
    Ok(values)
}

pub(super) fn reject_root_entries(
    object: &Object,
    node: Id,
    type_name: &str,
) -> Result<(), DocumentError> {
    match [PALETTE_FIELD, STYLE_PRESETS_FIELD]
        .into_iter()
        .find(|field| object.contains(field))
    {
        Some(field) => Err(invalid_style(
            node,
            format!("{type_name} nodes cannot have `{field}`"),
        )),
        None => Ok(()),
    }
}

pub(super) fn invalid_style(node: Id, message: impl Into<String>) -> DocumentError {
    DocumentError::new(ErrorCode::InvalidStyle, Some(node), message)
}
