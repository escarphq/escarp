// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use serde_json::{Map, Value};

use super::{
    DocumentError, ErrorCode, Id,
    color::parse_color,
    context::Context,
    fields::{Object, validate_name},
    limits::{MAX_PALETTE_SWATCHES, MAX_SWATCH_NAME_LENGTH},
    root_entries::take_root_entries,
};

pub(super) const PALETTE_FIELD: &str = "palette";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Swatch {
    pub id: Id,
    pub color: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

pub(super) fn parse_palette(
    object: &mut Object,
    node: Id,
    context: &mut Context,
) -> Result<Vec<Swatch>, DocumentError> {
    take_root_entries(object, PALETTE_FIELD, MAX_PALETTE_SWATCHES, node)?
        .into_iter()
        .map(|value| parse_swatch(value, node, context))
        .collect()
}

fn parse_swatch(value: Value, node: Id, context: &mut Context) -> Result<Swatch, DocumentError> {
    let mut swatch = Object::from_value(value, ErrorCode::InvalidStyle, Some(node), "a swatch")?;
    let id = context.take_element_id(&mut swatch)?;
    let color = parse_color(&mut swatch, "color")?;
    let name = swatch.optional_string("name")?;
    if let Some(name) = &name {
        validate_name(name, MAX_SWATCH_NAME_LENGTH, &swatch)?;
    }
    Ok(Swatch {
        id,
        color,
        name,
        extra: swatch.into_fields(),
    })
}
