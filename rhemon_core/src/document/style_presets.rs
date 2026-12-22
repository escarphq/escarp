// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use serde_json::{Map, Value};

use super::{
    Document, DocumentError, ErrorCode, Id, NodeKind, Style,
    context::Context,
    fields::{Object, validate_name},
    limits::{MAX_PRESET_NAME_LENGTH, MAX_STYLE_PRESETS},
    root_entries::{invalid_style, take_root_entries},
    style::{accepts_style, parse_preset_style},
};

pub(super) const STYLE_PRESETS_FIELD: &str = "stylePresets";
pub(super) const STYLE_PRESET_FIELD: &str = "stylePreset";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StylePreset {
    pub id: Id,
    pub name: String,
    pub style: Style,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

pub(super) fn parse_style_presets(
    object: &mut Object,
    node: Id,
    context: &mut Context,
) -> Result<Vec<StylePreset>, DocumentError> {
    take_root_entries(object, STYLE_PRESETS_FIELD, MAX_STYLE_PRESETS, node)?
        .into_iter()
        .map(|value| parse_style_preset(value, node, context))
        .collect()
}

pub(super) fn parse_style_preset_hint(
    object: &mut Object,
    node: Id,
    kind: &NodeKind,
) -> Result<Option<Id>, DocumentError> {
    if !object.contains(STYLE_PRESET_FIELD) {
        return Ok(None);
    }
    if !accepts_style(kind) {
        return Err(invalid_style(
            node,
            format!("{} nodes cannot have a style preset", kind.type_name()),
        ));
    }
    object.id(STYLE_PRESET_FIELD).map(Some)
}

pub(super) fn validate_style_preset_hints(document: &Document) -> Result<(), DocumentError> {
    let presets = document
        .node(document.root())
        .map(|root| root.kind.style_presets())
        .unwrap_or_default();
    let dangling = document.nodes().iter().find_map(|(&id, node)| {
        node.style_preset
            .filter(|hint| !presets.iter().any(|preset| preset.id == *hint))
            .map(|hint| (id, hint))
    });
    match dangling {
        Some((id, hint)) => Err(invalid_style(
            id,
            format!("the style preset {hint} does not exist in this document"),
        )),
        None => Ok(()),
    }
}

fn parse_style_preset(
    value: Value,
    node: Id,
    context: &mut Context,
) -> Result<StylePreset, DocumentError> {
    let mut preset =
        Object::from_value(value, ErrorCode::InvalidStyle, Some(node), "a style preset")?;
    let id = context.take_element_id(&mut preset)?;
    let name = preset.string("name")?;
    validate_name(&name, MAX_PRESET_NAME_LENGTH, &preset)?;
    let style = parse_preset_style(preset.required_nested("style")?)?;
    Ok(StylePreset {
        id,
        name,
        style,
        extra: preset.into_fields(),
    })
}
