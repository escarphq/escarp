// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use serde_json::{Map, Value};

use super::{
    DocumentError,
    color::parse_color,
    fields::Object,
    limits::{
        GRADIENT_ANGLE_RANGE, MAX_GRADIENT_RADIUS, MAX_GRADIENT_STOPS, MIN_GRADIENT_STOPS,
        SHARE_RANGE,
    },
    number::serialize_number,
};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Gradient {
    #[serde(flatten)]
    pub kind: GradientKind,
    pub stops: Vec<GradientStop>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum GradientKind {
    Linear {
        #[serde(serialize_with = "serialize_number")]
        angle: f64,
    },
    Radial {
        #[serde(serialize_with = "serialize_number")]
        x: f64,
        #[serde(serialize_with = "serialize_number")]
        y: f64,
        #[serde(serialize_with = "serialize_number")]
        radius: f64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GradientStop {
    pub color: String,
    #[serde(serialize_with = "serialize_number")]
    pub position: f64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

pub(super) fn parse_gradient(mut object: Object) -> Result<Gradient, DocumentError> {
    let kind = match object.string("type")?.as_str() {
        "linear" => GradientKind::Linear {
            angle: object.number_in("angle", &GRADIENT_ANGLE_RANGE)?,
        },
        "radial" => GradientKind::Radial {
            x: object.number_in("x", &SHARE_RANGE)?,
            y: object.number_in("y", &SHARE_RANGE)?,
            radius: object.positive_number("radius", MAX_GRADIENT_RADIUS)?,
        },
        _ => return Err(object.error("gradients must be linear or radial")),
    };
    let values = object.array("stops")?;
    if values.len() < MIN_GRADIENT_STOPS {
        return Err(object.error(format!(
            "gradients must have at least {MIN_GRADIENT_STOPS} stops"
        )));
    }
    object.ensure_max_entries("stops", values.len(), MAX_GRADIENT_STOPS)?;
    let stops = values
        .into_iter()
        .map(|value| parse_stop(object.entry(value, "a gradient stop")?))
        .collect::<Result<Vec<_>, _>>()?;
    if !stops.is_sorted_by_key(|stop| stop.position) {
        return Err(object.error("the positions of gradient stops must not decrease"));
    }
    Ok(Gradient {
        kind,
        stops,
        extra: object.into_fields(),
    })
}

fn parse_stop(mut object: Object) -> Result<GradientStop, DocumentError> {
    Ok(GradientStop {
        color: parse_color(&mut object, "color")?,
        position: object.number_in("position", &SHARE_RANGE)?,
        extra: object.into_fields(),
    })
}
