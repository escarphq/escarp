// SPDX-License-Identifier: AGPL-3.0-only

use serde::{Serialize, Serializer, ser::SerializeMap};
use serde_json::{Map, Value};

use super::{
    DocumentError, ErrorCode, Id,
    color::is_color,
    context::Context,
    fields::{Object, validate_text},
    layout::{is_frame_size, serialize_number},
    limits::{
        MAX_ALT_LENGTH, MAX_FRAME_SIZE, MAX_PATH_POINTS, MAX_STROKE_WIDTH, MIN_PATH_POINTS,
        PATH_COORDINATE_RANGE,
    },
};

#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    pub width: f64,
    pub height: f64,
    pub points: Vec<PathPoint>,
    pub closed: bool,
    pub fill: Option<String>,
    pub stroke: Option<Stroke>,
    pub alt: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PathPoint {
    #[serde(serialize_with = "serialize_number")]
    pub x: f64,
    #[serde(serialize_with = "serialize_number")]
    pub y: f64,
    #[serde(rename = "in", skip_serializing_if = "Option::is_none")]
    pub handle_in: Option<PathHandle>,
    #[serde(rename = "out", skip_serializing_if = "Option::is_none")]
    pub handle_out: Option<PathHandle>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PathHandle {
    #[serde(serialize_with = "serialize_number")]
    pub x: f64,
    #[serde(serialize_with = "serialize_number")]
    pub y: f64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Stroke {
    pub color: String,
    #[serde(serialize_with = "serialize_number")]
    pub width: f64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

struct Size(f64);

impl Serialize for Size {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serialize_number(&self.0, serializer)
    }
}

impl Path {
    pub(super) fn serialize_into<M: SerializeMap>(&self, map: &mut M) -> Result<(), M::Error> {
        map.serialize_entry("width", &Size(self.width))?;
        map.serialize_entry("height", &Size(self.height))?;
        map.serialize_entry("points", &self.points)?;
        if self.closed {
            map.serialize_entry("closed", &self.closed)?;
        }
        if let Some(fill) = &self.fill {
            map.serialize_entry("fill", fill)?;
        }
        if let Some(stroke) = &self.stroke {
            map.serialize_entry("stroke", stroke)?;
        }
        if !self.alt.is_empty() {
            map.serialize_entry("alt", &self.alt)?;
        }
        Ok(())
    }
}

pub(super) fn parse_path(
    object: &mut Object,
    node: Id,
    context: &mut Context,
) -> Result<Path, DocumentError> {
    object.set_code(ErrorCode::InvalidPath);
    let width = parse_size(object, "width")?;
    let height = parse_size(object, "height")?;
    let values = object.array("points")?;
    if values.len() < MIN_PATH_POINTS {
        return Err(object.error(format!("paths must have at least {MIN_PATH_POINTS} points")));
    }
    if values.len() > MAX_PATH_POINTS {
        return Err(DocumentError::new(
            ErrorCode::LimitExceeded,
            Some(node),
            format!("a path must not have more than {MAX_PATH_POINTS} points"),
        ));
    }
    context.count_path_points(values.len(), node)?;
    let points = values
        .into_iter()
        .map(|value| parse_point(value, node))
        .collect::<Result<Vec<_>, _>>()?;
    let closed = object.optional_bool("closed")?.unwrap_or(false);
    let fill = object.optional_string("fill")?;
    if let Some(fill) = &fill {
        if !closed {
            return Err(object.error("only closed paths can have a fill"));
        }
        if !is_color(fill) {
            return Err(object.error("fill must be a color in the form #rrggbb or #rrggbbaa"));
        }
    }
    let stroke = object
        .take("stroke")
        .map(|stroke| parse_stroke(stroke, node))
        .transpose()?;
    let alt = object.optional_string("alt")?.unwrap_or_default();
    if !alt.is_empty() && alt.trim().is_empty() {
        return Err(object.error("alternative text must not consist only of whitespace"));
    }
    validate_text(&alt, MAX_ALT_LENGTH, object)?;
    Ok(Path {
        width,
        height,
        points,
        closed,
        fill,
        stroke,
        alt,
    })
}

fn parse_size(object: &mut Object, key: &str) -> Result<f64, DocumentError> {
    let size = object.number(key)?;
    if !is_frame_size(size) {
        return Err(object.error(format!(
            "path sizes must be greater than 0 and at most {MAX_FRAME_SIZE}"
        )));
    }
    Ok(size)
}

fn parse_point(value: Value, node: Id) -> Result<PathPoint, DocumentError> {
    let mut object = Object::from_value(value, ErrorCode::InvalidPath, Some(node), "a path point")?;
    let (x, y) = parse_coordinates(&mut object)?;
    let handle_in = parse_handle(&mut object, "in", node)?;
    let handle_out = parse_handle(&mut object, "out", node)?;
    Ok(PathPoint {
        x,
        y,
        handle_in,
        handle_out,
        extra: object.into_fields(),
    })
}

fn parse_handle(
    point: &mut Object,
    key: &str,
    node: Id,
) -> Result<Option<PathHandle>, DocumentError> {
    let Some(value) = point.take(key) else {
        return Ok(None);
    };
    let mut object =
        Object::from_value(value, ErrorCode::InvalidPath, Some(node), "a path handle")?;
    let (x, y) = parse_coordinates(&mut object)?;
    Ok(Some(PathHandle {
        x,
        y,
        extra: object.into_fields(),
    }))
}

fn parse_coordinates(object: &mut Object) -> Result<(f64, f64), DocumentError> {
    let x = object.number("x")?;
    let y = object.number("y")?;
    if !PATH_COORDINATE_RANGE.contains(&x) || !PATH_COORDINATE_RANGE.contains(&y) {
        return Err(object.error(format!(
            "path coordinates must be between {} and {}",
            PATH_COORDINATE_RANGE.start(),
            PATH_COORDINATE_RANGE.end()
        )));
    }
    Ok((x, y))
}

fn parse_stroke(value: Value, node: Id) -> Result<Stroke, DocumentError> {
    let mut object = Object::from_value(value, ErrorCode::InvalidPath, Some(node), "a stroke")?;
    let color = object.string("color")?;
    if !is_color(&color) {
        return Err(object.error("stroke color must be in the form #rrggbb or #rrggbbaa"));
    }
    let width = object.number("width")?;
    if !(width > 0.0 && width <= MAX_STROKE_WIDTH) {
        return Err(object.error(format!(
            "stroke width must be greater than 0 and at most {MAX_STROKE_WIDTH}"
        )));
    }
    Ok(Stroke {
        color,
        width,
        extra: object.into_fields(),
    })
}
