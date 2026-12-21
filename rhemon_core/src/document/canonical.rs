// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::BTreeMap;

use serde::{Serialize, Serializer, ser::SerializeMap};
use serde_json::{Map, Value};

use super::{
    DocumentError, DocumentKind, ErrorCode, Id, Node, NodeKind, Source,
    context::Context,
    diagnostics::{DeferredDiagnostic, ValidatedDocument, ValidationLevel},
    fields::{Object, serialize_fields},
    limits::MAX_NODES,
    node::parse_node,
    source::parse_sources,
    structure::validate_structure,
};

pub const CURRENT_SCHEMA_VERSION: u64 = 1;

#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    root: Id,
    nodes: BTreeMap<Id, Node>,
    sources: BTreeMap<Id, Source>,
    extra: Map<String, Value>,
}

pub(super) struct Parts {
    pub(super) root: Id,
    pub(super) nodes: BTreeMap<Id, Node>,
    pub(super) sources: BTreeMap<Id, Source>,
    pub(super) extra: Map<String, Value>,
}

impl Document {
    pub(super) fn into_parts(self) -> Parts {
        Parts {
            root: self.root,
            nodes: self.nodes,
            sources: self.sources,
            extra: self.extra,
        }
    }

    pub(super) fn from_parts(parts: Parts) -> Self {
        Self {
            root: parts.root,
            nodes: parts.nodes,
            sources: parts.sources,
            extra: parts.extra,
        }
    }

    pub(super) fn nodes_mut(&mut self) -> &mut BTreeMap<Id, Node> {
        &mut self.nodes
    }

    pub fn kind(&self) -> DocumentKind {
        match self.node(self.root).map(|node| &node.kind) {
            Some(NodeKind::Profile { .. }) => DocumentKind::Profile,
            _ => DocumentKind::Article,
        }
    }

    pub fn from_slice(json: &[u8]) -> Result<Self, DocumentError> {
        let value = serde_json::from_slice(json).map_err(|_| {
            DocumentError::new(
                ErrorCode::InvalidDocument,
                None,
                "the document is not valid JSON",
            )
        })?;
        Self::from_value(value)
    }

    pub fn from_value(value: Value) -> Result<Self, DocumentError> {
        Self::from_value_with(value, DocumentKind::Article, ValidationLevel::Publication)
            .map(|validated| validated.document)
    }

    pub fn from_value_with(
        value: Value,
        kind: DocumentKind,
        level: ValidationLevel,
    ) -> Result<ValidatedDocument, DocumentError> {
        let mut object =
            Object::from_value(value, ErrorCode::InvalidDocument, None, "the document")?;
        match read_schema_version(&mut object)? {
            CURRENT_SCHEMA_VERSION => {
                let (document, diagnostics) = Self::from_current_schema(object, kind, level)?;
                Ok(ValidatedDocument::new(document, diagnostics))
            }
            version => Err(DocumentError::new(
                ErrorCode::UnsupportedSchemaVersion,
                None,
                format!(
                    "schema version {version} is not supported, the newest supported version is {CURRENT_SCHEMA_VERSION}"
                ),
            )),
        }
    }

    pub fn root(&self) -> Id {
        self.root
    }

    pub fn nodes(&self) -> &BTreeMap<Id, Node> {
        &self.nodes
    }

    pub fn node(&self, id: Id) -> Option<&Node> {
        self.nodes.get(&id)
    }

    pub fn sources(&self) -> &BTreeMap<Id, Source> {
        &self.sources
    }

    pub fn extra(&self) -> &Map<String, Value> {
        &self.extra
    }

    fn from_current_schema(
        mut object: Object,
        kind: DocumentKind,
        level: ValidationLevel,
    ) -> Result<(Self, Vec<DeferredDiagnostic>), DocumentError> {
        let root = object.id("root")?;
        let sources = object
            .take("sources")
            .map(parse_sources)
            .transpose()?
            .unwrap_or_default();
        let mut context = Context::new(&sources, level);
        let nodes = parse_nodes(object.required("nodes")?, &mut context)?;
        let diagnostics = context.into_diagnostics();
        let document = Self {
            root,
            nodes,
            sources,
            extra: object.into_fields(),
        };
        validate_structure(&document, kind)?;
        Ok((document, diagnostics))
    }
}

impl Serialize for Document {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("schema", &CURRENT_SCHEMA_VERSION)?;
        map.serialize_entry("root", &self.root)?;
        map.serialize_entry("nodes", &self.nodes)?;
        map.serialize_entry("sources", &self.sources)?;
        serialize_fields(&mut map, &self.extra)?;
        map.end()
    }
}

fn read_schema_version(object: &mut Object) -> Result<u64, DocumentError> {
    object
        .take("schema")
        .as_ref()
        .and_then(Value::as_u64)
        .filter(|version| *version > 0)
        .ok_or_else(|| {
            DocumentError::new(
                ErrorCode::InvalidSchemaVersion,
                None,
                "`schema` must be a positive integer",
            )
        })
}

fn parse_nodes(value: Value, context: &mut Context) -> Result<BTreeMap<Id, Node>, DocumentError> {
    let Value::Object(entries) = value else {
        return Err(DocumentError::new(
            ErrorCode::InvalidDocument,
            None,
            "`nodes` must be an object",
        ));
    };
    if entries.len() > MAX_NODES {
        return Err(DocumentError::new(
            ErrorCode::LimitExceeded,
            None,
            format!("a document must not contain more than {MAX_NODES} nodes"),
        ));
    }
    entries
        .into_iter()
        .map(|(key, value)| {
            let id = key.parse::<Id>()?;
            context.register_id(id)?;
            context.enter_node(id);
            Ok((id, parse_node(id, value, context)?))
        })
        .collect()
}
