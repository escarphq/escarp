// SPDX-License-Identifier: AGPL-3.0-only

use serde::{Serialize, ser::SerializeMap};
use serde_json::{Map, Value};

use super::{
    DocumentError, ErrorCode, Id, Inline,
    color::parse_optional_color,
    context::Context,
    fields::Object,
    inline::{parse_caption, parse_content},
    limits::{COLUMN_WIDTH_RANGE, MAX_TABLE_COLUMNS, MAX_TABLE_LINE_WIDTH, MAX_TABLE_ROWS},
    number::serialize_optional_number,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub caption: Option<Vec<Inline>>,
    pub columns: Vec<TableColumn>,
    pub rows: Vec<TableRow>,
    pub header_rows: u32,
    pub header_columns: u32,
    pub lines: Option<TableLines>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TableColumn {
    #[serde(
        serialize_with = "serialize_optional_number",
        skip_serializing_if = "Option::is_none"
    )]
    pub width: Option<f64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TableRow {
    pub cells: Vec<TableCell>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TableCell {
    pub id: Id,
    pub content: Vec<Inline>,
    #[serde(skip_serializing_if = "is_single")]
    pub colspan: u32,
    #[serde(skip_serializing_if = "is_single")]
    pub rowspan: u32,
    #[serde(flatten)]
    pub look: CellLook,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct CellLook {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<CellAlign>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valign: Option<CellVerticalAlign>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TableLines {
    pub show: LineVisibility,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(
        serialize_with = "serialize_optional_number",
        skip_serializing_if = "Option::is_none"
    )]
    pub width: Option<f64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LineVisibility {
    All,
    Rows,
    Outline,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CellAlign {
    Start,
    Center,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CellVerticalAlign {
    Top,
    Middle,
    Bottom,
}

impl Table {
    pub fn cells(&self) -> impl Iterator<Item = &TableCell> {
        self.rows.iter().flat_map(|row| &row.cells)
    }

    pub(super) fn cells_mut(&mut self) -> impl Iterator<Item = &mut TableCell> {
        self.rows.iter_mut().flat_map(|row| &mut row.cells)
    }

    pub(super) fn serialize_into<M: SerializeMap>(&self, map: &mut M) -> Result<(), M::Error> {
        if let Some(caption) = &self.caption {
            map.serialize_entry("caption", caption)?;
        }
        map.serialize_entry("columns", &self.columns)?;
        map.serialize_entry("rows", &self.rows)?;
        if self.header_rows != 0 {
            map.serialize_entry("headerRows", &self.header_rows)?;
        }
        if self.header_columns != 0 {
            map.serialize_entry("headerColumns", &self.header_columns)?;
        }
        if let Some(lines) = &self.lines {
            map.serialize_entry("lines", lines)?;
        }
        Ok(())
    }
}

pub(super) fn parse_table(
    object: &mut Object,
    node: Id,
    context: &mut Context,
) -> Result<Table, DocumentError> {
    object.set_code(ErrorCode::InvalidTable);
    let columns = object.array("columns")?;
    let column_count = parse_count(object, "columns", columns.len(), MAX_TABLE_COLUMNS)?;
    let rows = object.array("rows")?;
    let row_count = parse_count(object, "rows", rows.len(), MAX_TABLE_ROWS)?;
    context.count_content_items(columns.len() + rows.len(), node)?;
    let header_rows = object.optional_integer_in("headerRows", &(0..=row_count))?;
    let header_columns = object.optional_integer_in("headerColumns", &(0..=column_count))?;
    let lines = object.nested("lines")?.map(parse_lines).transpose()?;
    let columns = columns
        .into_iter()
        .map(|value| parse_column(object.entry(value, "a table column")?))
        .collect::<Result<Vec<_>, _>>()?;
    let caption = parse_caption(object, node, context)?;
    let mut grid = Grid::new(columns.len(), row_count);
    let rows = rows
        .into_iter()
        .map(|value| {
            parse_row(
                object.entry(value, "a table row")?,
                node,
                &mut grid,
                context,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Table {
        caption,
        columns,
        rows,
        header_rows: header_rows.unwrap_or(0),
        header_columns: header_columns.unwrap_or(0),
        lines,
    })
}

fn parse_count(object: &Object, key: &str, count: usize, max: u32) -> Result<u32, DocumentError> {
    if count == 0 {
        return Err(object.error(format!("`{key}` of a table must not be empty")));
    }
    u32::try_from(count)
        .ok()
        .filter(|count| *count <= max)
        .ok_or_else(|| object.limit_error(format!("tables must not have more than {max} {key}")))
}

fn parse_column(mut object: Object) -> Result<TableColumn, DocumentError> {
    Ok(TableColumn {
        width: object.optional_number_in("width", &COLUMN_WIDTH_RANGE)?,
        extra: object.into_fields(),
    })
}

fn parse_lines(mut object: Object) -> Result<TableLines, DocumentError> {
    Ok(TableLines {
        show: object.choice(
            "show",
            &[
                ("all", LineVisibility::All),
                ("rows", LineVisibility::Rows),
                ("outline", LineVisibility::Outline),
                ("none", LineVisibility::None),
            ],
        )?,
        color: parse_optional_color(&mut object, "color")?,
        width: object.optional_positive_number("width", MAX_TABLE_LINE_WIDTH)?,
        extra: object.into_fields(),
    })
}

fn parse_row(
    mut object: Object,
    node: Id,
    grid: &mut Grid,
    context: &mut Context,
) -> Result<TableRow, DocumentError> {
    let cells = object.array("cells")?;
    if cells.len() > grid.columns() {
        return Err(object.error("table rows must not have more cells than columns"));
    }
    context.count_content_items(cells.len(), node)?;
    let cells = cells
        .into_iter()
        .map(|value| parse_cell(object.entry(value, "a table cell")?, grid, context))
        .collect::<Result<Vec<_>, _>>()?;
    if !grid.finish_row() {
        return Err(object.error("the cells of a table must fill every row completely"));
    }
    Ok(TableRow {
        cells,
        extra: object.into_fields(),
    })
}

fn parse_cell(
    mut object: Object,
    grid: &mut Grid,
    context: &mut Context,
) -> Result<TableCell, DocumentError> {
    let id = context.take_element_id(&mut object)?;
    let colspan = object
        .optional_integer_in("colspan", &(1..=MAX_TABLE_COLUMNS))?
        .unwrap_or(1);
    let rowspan = object
        .optional_integer_in("rowspan", &(1..=MAX_TABLE_ROWS))?
        .unwrap_or(1);
    grid.place(colspan, rowspan)
        .map_err(|message| object.error(message))?;
    Ok(TableCell {
        id,
        content: parse_content(object.array("content")?, id, context)?,
        colspan,
        rowspan,
        look: parse_look(object)?,
    })
}

fn parse_look(mut object: Object) -> Result<CellLook, DocumentError> {
    Ok(CellLook {
        align: object.optional_choice(
            "align",
            &[
                ("start", CellAlign::Start),
                ("center", CellAlign::Center),
                ("end", CellAlign::End),
            ],
        )?,
        valign: object.optional_choice(
            "valign",
            &[
                ("top", CellVerticalAlign::Top),
                ("middle", CellVerticalAlign::Middle),
                ("bottom", CellVerticalAlign::Bottom),
            ],
        )?,
        fill: parse_optional_color(&mut object, "fill")?,
        extra: object.into_fields(),
    })
}

struct Grid {
    covered_until: Vec<u32>,
    rows: u32,
    row: u32,
    next_column: usize,
}

impl Grid {
    fn new(columns: usize, rows: u32) -> Self {
        Self {
            covered_until: vec![0; columns],
            rows,
            row: 0,
            next_column: 0,
        }
    }

    fn columns(&self) -> usize {
        self.covered_until.len()
    }

    fn place(&mut self, colspan: u32, rowspan: u32) -> Result<(), &'static str> {
        let (row, bottom) = (self.row, self.row + rowspan);
        if bottom > self.rows {
            return Err("table cells must not span beyond the last row");
        }
        while self
            .covered_until
            .get(self.next_column)
            .is_some_and(|&until| until > row)
        {
            self.next_column += 1;
        }
        if self.next_column == self.columns() {
            return Err("a table row has more cells than free columns");
        }
        for _ in 0..colspan {
            match self.covered_until.get_mut(self.next_column) {
                None => return Err("table cells must not span beyond the last column"),
                Some(until) if *until > row => return Err("table cells must not overlap"),
                Some(until) => *until = bottom,
            }
            self.next_column += 1;
        }
        Ok(())
    }

    fn finish_row(&mut self) -> bool {
        let is_filled = self.covered_until.iter().all(|&until| until > self.row);
        self.row += 1;
        self.next_column = 0;
        is_filled
    }
}

fn is_single(span: &u32) -> bool {
    *span == 1
}
