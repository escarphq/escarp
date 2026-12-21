// SPDX-License-Identifier: AGPL-3.0-only

use serde::{Serialize, Serializer, ser::SerializeMap};
use serde_json::{Map, Value};

use super::{
    DocumentError, ErrorCode, Id, Inline,
    color::parse_optional_color,
    context::Context,
    fields::{Object, validate_text},
    inline::parse_caption,
    limits::{
        CHART_VALUE_RANGE, MAX_CHART_CATEGORIES, MAX_CHART_DESCRIPTION_LENGTH,
        MAX_CHART_LABEL_LENGTH, MAX_CHART_SERIES, MAX_CHART_TITLE_LENGTH, MAX_CHART_UNIT_LENGTH,
    },
    number::{Number, serialize_optional_number},
};

#[derive(Debug, Clone, PartialEq)]
pub struct Chart {
    pub kind: ChartKind,
    pub title: String,
    pub description: String,
    pub categories: Vec<String>,
    pub series: Vec<ChartSeries>,
    pub unit: String,
    pub x_axis: CategoryAxis,
    pub y_axis: ValueAxis,
    pub horizontal: bool,
    pub stacked: bool,
    pub shows_values: bool,
    pub legend: Option<LegendPosition>,
    pub caption: Option<Vec<Inline>>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChartSeries {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(serialize_with = "serialize_values")]
    pub values: Vec<Option<f64>>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct CategoryAxis {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ValueAxis {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(
        serialize_with = "serialize_optional_number",
        skip_serializing_if = "Option::is_none"
    )]
    pub min: Option<f64>,
    #[serde(
        serialize_with = "serialize_optional_number",
        skip_serializing_if = "Option::is_none"
    )]
    pub max: Option<f64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ChartKind {
    Bar,
    Line,
    Area,
    Pie,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LegendPosition {
    Top,
    Bottom,
    None,
}

impl Chart {
    pub(super) fn serialize_into<M: SerializeMap>(&self, map: &mut M) -> Result<(), M::Error> {
        map.serialize_entry("chart", &self.kind)?;
        map.serialize_entry("title", &self.title)?;
        if !self.description.is_empty() {
            map.serialize_entry("description", &self.description)?;
        }
        map.serialize_entry("categories", &self.categories)?;
        map.serialize_entry("series", &self.series)?;
        if !self.unit.is_empty() {
            map.serialize_entry("unit", &self.unit)?;
        }
        if self.x_axis != CategoryAxis::default() {
            map.serialize_entry("xAxis", &self.x_axis)?;
        }
        if self.y_axis != ValueAxis::default() {
            map.serialize_entry("yAxis", &self.y_axis)?;
        }
        for (key, is_set) in [
            ("horizontal", self.horizontal),
            ("stacked", self.stacked),
            ("values", self.shows_values),
        ] {
            if is_set {
                map.serialize_entry(key, &is_set)?;
            }
        }
        if let Some(legend) = &self.legend {
            map.serialize_entry("legend", legend)?;
        }
        if let Some(caption) = &self.caption {
            map.serialize_entry("caption", caption)?;
        }
        Ok(())
    }
}

pub(super) fn parse_chart(
    object: &mut Object,
    node: Id,
    context: &mut Context,
) -> Result<Chart, DocumentError> {
    object.set_code(ErrorCode::InvalidChart);
    let kind = object.choice(
        "chart",
        &[
            ("bar", ChartKind::Bar),
            ("line", ChartKind::Line),
            ("area", ChartKind::Area),
            ("pie", ChartKind::Pie),
        ],
    )?;
    if kind == ChartKind::Pie && (object.contains("xAxis") || object.contains("yAxis")) {
        return Err(object.error("pie charts cannot have axes"));
    }
    let title = object.string("title")?;
    validate_text(&title, MAX_CHART_TITLE_LENGTH, object)?;
    let description = parse_label(object, "description", MAX_CHART_DESCRIPTION_LENGTH)?;
    let categories = parse_categories(object, node, context)?;
    let series = parse_series_list(object, node, categories.len(), context)?;
    let chart = Chart {
        kind,
        title,
        description,
        categories,
        series,
        unit: parse_label(object, "unit", MAX_CHART_UNIT_LENGTH)?,
        x_axis: object
            .nested("xAxis")?
            .map(parse_category_axis)
            .transpose()?
            .unwrap_or_default(),
        y_axis: object
            .nested("yAxis")?
            .map(parse_value_axis)
            .transpose()?
            .unwrap_or_default(),
        horizontal: object.optional_bool("horizontal")?.unwrap_or(false),
        stacked: object.optional_bool("stacked")?.unwrap_or(false),
        shows_values: object.optional_bool("values")?.unwrap_or(false),
        legend: object.optional_choice(
            "legend",
            &[
                ("top", LegendPosition::Top),
                ("bottom", LegendPosition::Bottom),
                ("none", LegendPosition::None),
            ],
        )?,
        caption: parse_caption(object, node, context)?,
    };
    if chart.horizontal && kind != ChartKind::Bar {
        return Err(object.error("only bar charts can be horizontal"));
    }
    if chart.stacked && !matches!(kind, ChartKind::Bar | ChartKind::Area) {
        return Err(object.error("only bar and area charts can be stacked"));
    }
    if let Some(problem) = find_missing_part(&chart) {
        context.defer_in_draft(object.error(problem))?;
    }
    Ok(chart)
}

fn parse_label(object: &mut Object, key: &str, max_length: usize) -> Result<String, DocumentError> {
    let label = object.optional_string(key)?.unwrap_or_default();
    validate_text(&label, max_length, object)?;
    Ok(label)
}

fn parse_categories(
    object: &mut Object,
    node: Id,
    context: &mut Context,
) -> Result<Vec<String>, DocumentError> {
    let values = object.array("categories")?;
    object.ensure_max_entries("categories", values.len(), MAX_CHART_CATEGORIES)?;
    context.count_content_items(values.len(), node)?;
    values
        .into_iter()
        .map(|value| {
            let Value::String(category) = value else {
                return Err(object.error("chart categories must be strings"));
            };
            validate_text(&category, MAX_CHART_LABEL_LENGTH, object)?;
            Ok(category)
        })
        .collect()
}

fn parse_series_list(
    object: &mut Object,
    node: Id,
    category_count: usize,
    context: &mut Context,
) -> Result<Vec<ChartSeries>, DocumentError> {
    let values = object.array("series")?;
    object.ensure_max_entries("series", values.len(), MAX_CHART_SERIES)?;
    values
        .into_iter()
        .map(|value| {
            let series = object.entry(value, "a chart series")?;
            parse_series(series, node, category_count, context)
        })
        .collect()
}

fn parse_series(
    mut object: Object,
    node: Id,
    category_count: usize,
    context: &mut Context,
) -> Result<ChartSeries, DocumentError> {
    let name = object.string("name")?;
    validate_text(&name, MAX_CHART_LABEL_LENGTH, &object)?;
    let color = parse_optional_color(&mut object, "color")?;
    let values = object.array("values")?;
    if values.len() != category_count {
        return Err(object.error("chart series must have exactly one value for every category"));
    }
    context.count_content_items(values.len(), node)?;
    let values = values
        .iter()
        .map(|value| parse_value(value, &object))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ChartSeries {
        name,
        color,
        values,
        extra: object.into_fields(),
    })
}

fn parse_value(value: &Value, series: &Object) -> Result<Option<f64>, DocumentError> {
    if value.is_null() {
        return Ok(None);
    }
    value
        .as_f64()
        .filter(|number| CHART_VALUE_RANGE.contains(number))
        .map(Some)
        .ok_or_else(|| {
            series.error(format!(
                "chart values must be null or numbers between {} and {}",
                CHART_VALUE_RANGE.start(),
                CHART_VALUE_RANGE.end()
            ))
        })
}

fn parse_category_axis(mut object: Object) -> Result<CategoryAxis, DocumentError> {
    Ok(CategoryAxis {
        title: parse_label(&mut object, "title", MAX_CHART_LABEL_LENGTH)?,
        extra: object.into_fields(),
    })
}

fn parse_value_axis(mut object: Object) -> Result<ValueAxis, DocumentError> {
    let title = parse_label(&mut object, "title", MAX_CHART_LABEL_LENGTH)?;
    let min = object.optional_number_in("min", &CHART_VALUE_RANGE)?;
    let max = object.optional_number_in("max", &CHART_VALUE_RANGE)?;
    if let (Some(min), Some(max)) = (min, max)
        && min >= max
    {
        return Err(object.error("the minimum of an axis must be less than its maximum"));
    }
    Ok(ValueAxis {
        title,
        min,
        max,
        extra: object.into_fields(),
    })
}

fn find_missing_part(chart: &Chart) -> Option<&'static str> {
    if chart.title.trim().is_empty() {
        return Some("charts need a title that is not only whitespace");
    }
    let numbers: Vec<f64> = chart
        .series
        .iter()
        .flat_map(|series| &series.values)
        .flatten()
        .copied()
        .collect();
    if numbers.is_empty() {
        return Some("charts need at least one category, one series and one number");
    }
    let has_unnamed_series = chart
        .series
        .iter()
        .any(|series| series.name.trim().is_empty());
    if chart.series.len() > 1 && has_unnamed_series {
        return Some("every series needs a name when a chart has more than one");
    }
    if chart.kind != ChartKind::Pie {
        return None;
    }
    if chart.series.len() != 1 {
        return Some("pie charts need exactly one series");
    }
    if numbers.iter().any(|number| *number < 0.0) {
        return Some("pie charts must not have negative values");
    }
    (numbers.iter().sum::<f64>() <= 0.0)
        .then_some("the values of a pie chart must have a positive sum")
}

fn serialize_values<S: Serializer>(
    values: &[Option<f64>],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(values.iter().map(|value| value.map(Number)))
}
