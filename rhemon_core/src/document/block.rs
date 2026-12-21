// SPDX-License-Identifier: AGPL-3.0-only

use serde::{Serialize, Serializer, ser::SerializeMap};
use serde_json::{Map, Value};

use super::{
    DocumentError, ErrorCode, Id,
    context::Context,
    fields::{Object, serialize_fields},
    inline::{Inline, parse_content, parse_optional_content},
};

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub kind: BlockKind,
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BlockKind {
    Paragraph {
        id: Id,
        content: Vec<Inline>,
    },
    Quote {
        id: Id,
        content: Vec<Inline>,
        attribution: Option<Vec<Inline>>,
    },
    List {
        id: Id,
        ordered: bool,
        items: Vec<ListItem>,
    },
    Unknown {
        block_type: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListItem {
    pub id: Id,
    pub content: Vec<Inline>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl BlockKind {
    pub fn type_name(&self) -> &str {
        match self {
            Self::Paragraph { .. } => "paragraph",
            Self::Quote { .. } => "quote",
            Self::List { .. } => "list",
            Self::Unknown { block_type } => block_type,
        }
    }
}

impl Serialize for Block {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("type", self.kind.type_name())?;
        match &self.kind {
            BlockKind::Paragraph { id, content } => {
                map.serialize_entry("id", id)?;
                map.serialize_entry("content", content)?;
            }
            BlockKind::Quote {
                id,
                content,
                attribution,
            } => {
                map.serialize_entry("id", id)?;
                map.serialize_entry("content", content)?;
                if let Some(attribution) = attribution {
                    map.serialize_entry("attribution", attribution)?;
                }
            }
            BlockKind::List { id, ordered, items } => {
                map.serialize_entry("id", id)?;
                map.serialize_entry("ordered", ordered)?;
                map.serialize_entry("items", items)?;
            }
            BlockKind::Unknown { .. } => {}
        }
        serialize_fields(&mut map, &self.extra)?;
        map.end()
    }
}

pub(super) fn parse_blocks(
    values: Vec<Value>,
    node: Id,
    context: &mut Context,
) -> Result<Vec<Block>, DocumentError> {
    if values.is_empty() {
        return Err(DocumentError::new(
            ErrorCode::InvalidNode,
            Some(node),
            "text nodes must contain at least one block",
        ));
    }
    context.count_content_items(values.len(), node)?;
    values
        .into_iter()
        .map(|value| parse_block(value, node, context))
        .collect()
}

fn parse_block(value: Value, node: Id, context: &mut Context) -> Result<Block, DocumentError> {
    let mut object = Object::from_value(value, ErrorCode::InvalidNode, Some(node), "a block")?;
    let block_type = object.string("type")?;
    let kind = match block_type.as_str() {
        "paragraph" => {
            let id = context.take_element_id(&mut object)?;
            let content = parse_content(object.array("content")?, id, context)?;
            BlockKind::Paragraph { id, content }
        }
        "quote" => {
            let id = context.take_element_id(&mut object)?;
            BlockKind::Quote {
                id,
                content: parse_content(object.array("content")?, id, context)?,
                attribution: parse_optional_content(&mut object, "attribution", id, context)?,
            }
        }
        "list" => {
            let id = context.take_element_id(&mut object)?;
            let ordered = object.bool("ordered")?;
            let items = parse_list_items(object.array("items")?, id, context)?;
            BlockKind::List { id, ordered, items }
        }
        _ => BlockKind::Unknown { block_type },
    };
    Ok(Block {
        kind,
        extra: object.into_fields(),
    })
}

fn parse_list_items(
    values: Vec<Value>,
    list: Id,
    context: &mut Context,
) -> Result<Vec<ListItem>, DocumentError> {
    if values.is_empty() {
        return Err(DocumentError::new(
            ErrorCode::InvalidNode,
            Some(list),
            "lists must contain at least one item",
        ));
    }
    context.count_content_items(values.len(), list)?;
    values
        .into_iter()
        .map(|value| {
            let mut object =
                Object::from_value(value, ErrorCode::InvalidNode, Some(list), "a list item")?;
            let id = context.take_element_id(&mut object)?;
            let content = parse_content(object.array("content")?, id, context)?;
            Ok(ListItem {
                id,
                content,
                extra: object.into_fields(),
            })
        })
        .collect()
}
