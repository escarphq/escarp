// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeMap;

use serde::{Serialize, Serializer, ser::SerializeMap};
use serde_json::{Map, Value};

use super::{
    DocumentError, ErrorCode, Id,
    fields::{Object, serialize_fields},
    limits::{
        CANVAS_HEIGHT_RANGE, CANVAS_WIDTH_RANGE, FRAME_POSITION_RANGE, FRAME_ROTATION_RANGE,
        FRAME_Z_RANGE, MAX_FRAME_SIZE,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Breakpoint {
    Compact,
    Medium,
    Wide,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub kind: LayoutKind,
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutKind {
    Free { width: u32, height: u32 },
    Unknown { mode: String },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Frame {
    #[serde(serialize_with = "serialize_number")]
    pub x: f64,
    #[serde(serialize_with = "serialize_number")]
    pub y: f64,
    #[serde(serialize_with = "serialize_number")]
    pub width: f64,
    #[serde(serialize_with = "serialize_number")]
    pub height: f64,
    #[serde(serialize_with = "serialize_number", skip_serializing_if = "is_zero")]
    pub rotation: f64,
    pub z: i32,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl LayoutKind {
    pub fn mode(&self) -> &str {
        match self {
            Self::Free { .. } => "free",
            Self::Unknown { mode } => mode,
        }
    }

    pub fn is_free(&self) -> bool {
        matches!(self, Self::Free { .. })
    }
}

impl Serialize for Layout {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("mode", self.kind.mode())?;
        if let LayoutKind::Free { width, height } = &self.kind {
            map.serialize_entry("width", width)?;
            map.serialize_entry("height", height)?;
        }
        serialize_fields(&mut map, &self.extra)?;
        map.end()
    }
}

impl Breakpoint {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Medium => "medium",
            Self::Wide => "wide",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        match name {
            "compact" => Some(Self::Compact),
            "medium" => Some(Self::Medium),
            "wide" => Some(Self::Wide),
            _ => None,
        }
    }
}

pub(super) fn parse_layouts(
    value: Value,
    node: Id,
) -> Result<BTreeMap<Breakpoint, Layout>, DocumentError> {
    let Value::Object(entries) = value else {
        return Err(invalid_layout(node, "`layouts` must be an object"));
    };
    entries
        .into_iter()
        .map(|(name, value)| {
            let breakpoint = Breakpoint::from_name(&name).ok_or_else(|| {
                invalid_layout(
                    node,
                    "layouts must use the breakpoints compact, medium or wide",
                )
            })?;
            Ok((breakpoint, parse_layout(value, node)?))
        })
        .collect()
}

pub(super) fn parse_frames(
    value: Value,
    node: Id,
) -> Result<BTreeMap<Breakpoint, Frame>, DocumentError> {
    let Value::Object(entries) = value else {
        return Err(invalid_frame(node, "`frames` must be an object"));
    };
    entries
        .into_iter()
        .map(|(name, value)| {
            let breakpoint = Breakpoint::from_name(&name).ok_or_else(|| {
                invalid_frame(
                    node,
                    "frames must use the breakpoints compact, medium or wide",
                )
            })?;
            Ok((breakpoint, parse_frame(value, node)?))
        })
        .collect()
}

fn parse_layout(value: Value, node: Id) -> Result<Layout, DocumentError> {
    let mut object = Object::from_value(value, ErrorCode::InvalidLayout, Some(node), "a layout")?;
    let mode = object.string("mode")?;
    let kind = match mode.as_str() {
        "free" => parse_free_layout(&mut object)?,
        _ => LayoutKind::Unknown { mode },
    };
    Ok(Layout {
        kind,
        extra: object.into_fields(),
    })
}

fn parse_free_layout(object: &mut Object) -> Result<LayoutKind, DocumentError> {
    let width = object.integer("width")?;
    let width = u32::try_from(width)
        .ok()
        .filter(|width| CANVAS_WIDTH_RANGE.contains(width))
        .ok_or_else(|| {
            object.error(format!(
                "layout width must be between {} and {}",
                CANVAS_WIDTH_RANGE.start(),
                CANVAS_WIDTH_RANGE.end()
            ))
        })?;
    let height = object.integer("height")?;
    let height = u32::try_from(height)
        .ok()
        .filter(|height| CANVAS_HEIGHT_RANGE.contains(height))
        .ok_or_else(|| {
            object.error(format!(
                "layout height must be between {} and {}",
                CANVAS_HEIGHT_RANGE.start(),
                CANVAS_HEIGHT_RANGE.end()
            ))
        })?;
    Ok(LayoutKind::Free { width, height })
}

fn parse_frame(value: Value, node: Id) -> Result<Frame, DocumentError> {
    let mut object = Object::from_value(value, ErrorCode::InvalidFrame, Some(node), "a frame")?;
    let x = object.number("x")?;
    let y = object.number("y")?;
    if !FRAME_POSITION_RANGE.contains(&x) || !FRAME_POSITION_RANGE.contains(&y) {
        return Err(object.error(format!(
            "frame positions must be between {} and {}",
            FRAME_POSITION_RANGE.start(),
            FRAME_POSITION_RANGE.end()
        )));
    }
    let width = object.number("width")?;
    let height = object.number("height")?;
    if !is_frame_size(width) || !is_frame_size(height) {
        return Err(object.error(format!(
            "frame sizes must be greater than 0 and at most {MAX_FRAME_SIZE}"
        )));
    }
    let rotation = object.optional_number("rotation")?.unwrap_or(0.0);
    if !FRAME_ROTATION_RANGE.contains(&rotation) {
        return Err(object.error(format!(
            "frame rotation must be between {} and {}",
            FRAME_ROTATION_RANGE.start(),
            FRAME_ROTATION_RANGE.end()
        )));
    }
    let z = object.integer("z")?;
    let z = i32::try_from(z)
        .ok()
        .filter(|z| FRAME_Z_RANGE.contains(z))
        .ok_or_else(|| {
            object.error(format!(
                "frame z must be between {} and {}",
                FRAME_Z_RANGE.start(),
                FRAME_Z_RANGE.end()
            ))
        })?;
    Ok(Frame {
        x,
        y,
        width,
        height,
        rotation,
        z,
        extra: object.into_fields(),
    })
}

fn is_frame_size(size: f64) -> bool {
    size > 0.0 && size <= MAX_FRAME_SIZE
}

fn invalid_layout(node: Id, message: &str) -> DocumentError {
    DocumentError::new(ErrorCode::InvalidLayout, Some(node), message)
}

fn invalid_frame(node: Id, message: &str) -> DocumentError {
    DocumentError::new(ErrorCode::InvalidFrame, Some(node), message)
}

fn serialize_number<S: Serializer>(value: &f64, serializer: S) -> Result<S::Ok, S::Error> {
    if value.fract() == 0.0 {
        serializer.serialize_i64(*value as i64)
    } else {
        serializer.serialize_f64(*value)
    }
}

fn is_zero(value: &f64) -> bool {
    *value == 0.0
}
