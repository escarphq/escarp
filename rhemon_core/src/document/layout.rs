// SPDX-License-Identifier: AGPL-3.0-only

use std::{collections::BTreeMap, ops::RangeInclusive};

use serde::{Serialize, Serializer, ser::SerializeMap};
use serde_json::{Map, Value};

use super::{
    DocumentError, ErrorCode, Id,
    fields::{Object, serialize_fields},
    limits::{
        AUTO_LAYOUT_SPACING_RANGE, CANVAS_HEIGHT_RANGE, CANVAS_WIDTH_RANGE,
        COLUMN_GRID_COUNT_RANGE, FRAME_POSITION_RANGE, FRAME_ROTATION_RANGE, FRAME_Z_RANGE,
        GROUP_WIDTH_RANGE, MAX_FRAME_SIZE,
    },
    number::{is_zero, serialize_number},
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
    Free {
        width: u32,
        height: u32,
        padding_bottom: u32,
        column_grid: Option<ColumnGrid>,
    },
    Auto {
        direction: AutoDirection,
        gap: u32,
        padding: u32,
        align: AutoAlign,
    },
    Unknown {
        mode: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ColumnGrid {
    pub count: u32,
    #[serde(skip_serializing_if = "is_zero_spacing")]
    pub gutter: u32,
    #[serde(skip_serializing_if = "is_zero_spacing")]
    pub margin: u32,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AutoDirection {
    Row,
    Column,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AutoAlign {
    Start,
    Center,
    End,
    Stretch,
}

const COLUMN_GRID_FIELD: &str = "columnGrid";

pub(super) struct LayoutRules {
    width: RangeInclusive<u32>,
    allows_auto: bool,
    allows_padding_bottom: bool,
}

pub(super) const ROOT_LAYOUTS: LayoutRules = LayoutRules {
    width: CANVAS_WIDTH_RANGE,
    allows_auto: false,
    allows_padding_bottom: true,
};

pub(super) const GROUP_LAYOUTS: LayoutRules = LayoutRules {
    width: GROUP_WIDTH_RANGE,
    allows_auto: true,
    allows_padding_bottom: false,
};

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
            Self::Auto { .. } => "auto",
            Self::Unknown { mode } => mode,
        }
    }

    pub fn is_free(&self) -> bool {
        matches!(self, Self::Free { .. })
    }

    pub fn places_children(&self) -> bool {
        !matches!(self, Self::Auto { .. })
    }
}

impl Serialize for Layout {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("mode", self.kind.mode())?;
        match &self.kind {
            LayoutKind::Free {
                width,
                height,
                padding_bottom,
                column_grid,
            } => {
                map.serialize_entry("width", width)?;
                map.serialize_entry("height", height)?;
                if *padding_bottom != 0 {
                    map.serialize_entry("paddingBottom", padding_bottom)?;
                }
                if let Some(column_grid) = column_grid {
                    map.serialize_entry("columnGrid", column_grid)?;
                }
            }
            LayoutKind::Auto {
                direction,
                gap,
                padding,
                align,
            } => {
                map.serialize_entry("direction", direction)?;
                map.serialize_entry("gap", gap)?;
                map.serialize_entry("padding", padding)?;
                map.serialize_entry("align", align)?;
            }
            LayoutKind::Unknown { .. } => {}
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
    rules: &LayoutRules,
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
            Ok((breakpoint, parse_layout(value, node, rules)?))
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

fn parse_layout(value: Value, node: Id, rules: &LayoutRules) -> Result<Layout, DocumentError> {
    let mut object = Object::from_value(value, ErrorCode::InvalidLayout, Some(node), "a layout")?;
    let mode = object.string("mode")?;
    let kind = match mode.as_str() {
        "free" => parse_free_layout(&mut object, rules)?,
        "auto" if rules.allows_auto => parse_auto_layout(&mut object)?,
        "auto" => return Err(object.error("this node cannot use an auto layout")),
        _ => LayoutKind::Unknown { mode },
    };
    if matches!(kind, LayoutKind::Auto { .. }) && object.contains(COLUMN_GRID_FIELD) {
        return Err(object.error("only free layouts can have a column grid"));
    }
    Ok(Layout {
        kind,
        extra: object.into_fields(),
    })
}

fn parse_free_layout(
    object: &mut Object,
    rules: &LayoutRules,
) -> Result<LayoutKind, DocumentError> {
    let width_range = &rules.width;
    let width = object.integer("width")?;
    let width = u32::try_from(width)
        .ok()
        .filter(|width| width_range.contains(width))
        .ok_or_else(|| {
            object.error(format!(
                "layout width must be between {} and {}",
                width_range.start(),
                width_range.end()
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
    let padding_bottom = if rules.allows_padding_bottom {
        parse_optional_spacing(object, "paddingBottom")?
    } else {
        0
    };
    let column_grid = object
        .nested(COLUMN_GRID_FIELD)?
        .map(parse_column_grid)
        .transpose()?;
    Ok(LayoutKind::Free {
        width,
        height,
        padding_bottom,
        column_grid,
    })
}

fn parse_column_grid(mut object: Object) -> Result<ColumnGrid, DocumentError> {
    let count = object.integer("count")?;
    let count = u32::try_from(count)
        .ok()
        .filter(|count| COLUMN_GRID_COUNT_RANGE.contains(count))
        .ok_or_else(|| {
            object.error(format!(
                "column grids must have between {} and {} columns",
                COLUMN_GRID_COUNT_RANGE.start(),
                COLUMN_GRID_COUNT_RANGE.end()
            ))
        })?;
    let gutter = parse_optional_spacing(&mut object, "gutter")?;
    let margin = parse_optional_spacing(&mut object, "margin")?;
    Ok(ColumnGrid {
        count,
        gutter,
        margin,
        extra: object.into_fields(),
    })
}

fn parse_auto_layout(object: &mut Object) -> Result<LayoutKind, DocumentError> {
    let direction = match object.string("direction")?.as_str() {
        "row" => AutoDirection::Row,
        "column" => AutoDirection::Column,
        _ => return Err(object.error("auto layout direction must be row or column")),
    };
    let gap = parse_spacing(object, "gap")?;
    let padding = parse_spacing(object, "padding")?;
    let align = match object.string("align")?.as_str() {
        "start" => AutoAlign::Start,
        "center" => AutoAlign::Center,
        "end" => AutoAlign::End,
        "stretch" => AutoAlign::Stretch,
        _ => {
            return Err(object.error("auto layout alignment must be start, center, end or stretch"));
        }
    };
    Ok(LayoutKind::Auto {
        direction,
        gap,
        padding,
        align,
    })
}

fn parse_optional_spacing(object: &mut Object, key: &str) -> Result<u32, DocumentError> {
    if object.contains(key) {
        parse_spacing(object, key)
    } else {
        Ok(0)
    }
}

fn parse_spacing(object: &mut Object, key: &str) -> Result<u32, DocumentError> {
    let value = object.integer(key)?;
    u32::try_from(value)
        .ok()
        .filter(|value| AUTO_LAYOUT_SPACING_RANGE.contains(value))
        .ok_or_else(|| {
            object.error(format!(
                "layout {key} must be between {} and {}",
                AUTO_LAYOUT_SPACING_RANGE.start(),
                AUTO_LAYOUT_SPACING_RANGE.end()
            ))
        })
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

fn is_zero_spacing(spacing: &u32) -> bool {
    *spacing == 0
}

pub(super) fn is_frame_size(size: f64) -> bool {
    size > 0.0 && size <= MAX_FRAME_SIZE
}

fn invalid_layout(node: Id, message: &str) -> DocumentError {
    DocumentError::new(ErrorCode::InvalidLayout, Some(node), message)
}

fn invalid_frame(node: Id, message: &str) -> DocumentError {
    DocumentError::new(ErrorCode::InvalidFrame, Some(node), message)
}
