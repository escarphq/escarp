// SPDX-License-Identifier: AGPL-3.0-only

use serde::{Serialize, ser::SerializeMap};
use serde_json::{Map, Value};

use super::{
    DocumentError, ErrorCode, Id,
    color::parse_color,
    fields::{Object, parse_optional_alt},
    limits::{FRAME_Z_RANGE, MAX_CONNECTOR_WIDTH},
    number::serialize_number,
    style::{LineStyle, parse_line_style},
};

const MARKERS: [(&str, ConnectorMarker); 5] = [
    ("arrow", ConnectorMarker::Arrow),
    ("triangle", ConnectorMarker::Triangle),
    ("circle", ConnectorMarker::Circle),
    ("diamond", ConnectorMarker::Diamond),
    ("bar", ConnectorMarker::Bar),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Connector {
    pub from: ConnectorEnd,
    pub to: ConnectorEnd,
    pub route: Option<ConnectorRoute>,
    pub stroke: ConnectorStroke,
    pub start: Option<ConnectorMarker>,
    pub end: Option<ConnectorMarker>,
    pub z: i32,
    pub alt: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConnectorEnd {
    pub node: Id,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<ConnectorSide>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConnectorStroke {
    pub color: String,
    #[serde(serialize_with = "serialize_number")]
    pub width: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<LineStyle>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnectorSide {
    Top,
    Right,
    Bottom,
    Left,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnectorRoute {
    Elbow,
    Curve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnectorMarker {
    Arrow,
    Triangle,
    Circle,
    Diamond,
    Bar,
}

impl Connector {
    pub fn end_nodes(&self) -> [Id; 2] {
        [self.from.node, self.to.node]
    }

    pub(super) fn describe_like(&mut self, other: &Self) {
        self.alt.clone_from(&other.alt);
        self.from.extra.clone_from(&other.from.extra);
        self.to.extra.clone_from(&other.to.extra);
        self.stroke.extra.clone_from(&other.stroke.extra);
    }

    pub(super) fn describes_like(&self, other: &Self) -> bool {
        self.alt == other.alt
            && self.from.extra == other.from.extra
            && self.to.extra == other.to.extra
            && self.stroke.extra == other.stroke.extra
    }

    pub(super) fn clear_description(&mut self) {
        self.alt.clear();
        self.from.extra.clear();
        self.to.extra.clear();
        self.stroke.extra.clear();
    }

    pub(super) fn serialize_into<M: SerializeMap>(&self, map: &mut M) -> Result<(), M::Error> {
        map.serialize_entry("from", &self.from)?;
        map.serialize_entry("to", &self.to)?;
        if let Some(route) = &self.route {
            map.serialize_entry("route", route)?;
        }
        map.serialize_entry("stroke", &self.stroke)?;
        if let Some(start) = &self.start {
            map.serialize_entry("start", start)?;
        }
        if let Some(end) = &self.end {
            map.serialize_entry("end", end)?;
        }
        if self.z != 0 {
            map.serialize_entry("z", &self.z)?;
        }
        if !self.alt.is_empty() {
            map.serialize_entry("alt", &self.alt)?;
        }
        Ok(())
    }
}

pub(super) fn parse_connector(object: &mut Object) -> Result<Connector, DocumentError> {
    object.set_code(ErrorCode::InvalidConnector);
    Ok(Connector {
        from: parse_end(object, "from")?,
        to: parse_end(object, "to")?,
        route: object.optional_choice(
            "route",
            &[
                ("elbow", ConnectorRoute::Elbow),
                ("curve", ConnectorRoute::Curve),
            ],
        )?,
        stroke: parse_stroke(object)?,
        start: object.optional_choice("start", &MARKERS)?,
        end: object.optional_choice("end", &MARKERS)?,
        z: object
            .optional_integer_in("z", &FRAME_Z_RANGE)?
            .unwrap_or(0),
        alt: parse_optional_alt(object)?,
    })
}

fn parse_end(object: &mut Object, key: &str) -> Result<ConnectorEnd, DocumentError> {
    let mut end = object.required_nested(key)?;
    Ok(ConnectorEnd {
        node: end.id("node")?,
        side: end.optional_choice(
            "side",
            &[
                ("top", ConnectorSide::Top),
                ("right", ConnectorSide::Right),
                ("bottom", ConnectorSide::Bottom),
                ("left", ConnectorSide::Left),
            ],
        )?,
        extra: end.into_fields(),
    })
}

fn parse_stroke(object: &mut Object) -> Result<ConnectorStroke, DocumentError> {
    let mut stroke = object.required_nested("stroke")?;
    Ok(ConnectorStroke {
        color: parse_color(&mut stroke, "color")?,
        width: stroke.positive_number("width", MAX_CONNECTOR_WIDTH)?,
        line: parse_line_style(&mut stroke)?,
        extra: stroke.into_fields(),
    })
}
