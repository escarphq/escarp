// SPDX-License-Identifier: AGPL-3.0-only

use super::{DocumentError, fields::Object};

pub(super) fn is_color(value: &str) -> bool {
    let Some(hex) = value.strip_prefix('#') else {
        return false;
    };
    matches!(hex.len(), 6 | 8) && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub(super) fn parse_color(object: &mut Object, key: &str) -> Result<String, DocumentError> {
    let color = object.string(key)?;
    ensure_color(object, key, color)
}

pub(super) fn parse_optional_color(
    object: &mut Object,
    key: &str,
) -> Result<Option<String>, DocumentError> {
    object
        .optional_string(key)?
        .map(|color| ensure_color(object, key, color))
        .transpose()
}

fn ensure_color(object: &Object, key: &str, color: String) -> Result<String, DocumentError> {
    if is_color(&color) {
        return Ok(color);
    }
    Err(object.error(format!(
        "`{key}` must be a color in the form #rrggbb or #rrggbbaa"
    )))
}
