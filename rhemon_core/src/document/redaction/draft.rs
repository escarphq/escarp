// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeSet, HashMap, HashSet};

use serde_json::Value;

use super::{
    IdMapping, RedactError, RedactionTargets,
    apply::{
        clear_connection, drop_locators_of_redacted_sources, find_connections, layout_containers,
        mark_heading, marker_node, marker_paragraph, redact_cell, redaction_inline,
        remove_connectors, replace_with_marker,
    },
    elements::holds_retired_content,
    names::{clear_all_names, clear_names, clear_names_around, nodes_holding},
    redact_draft, remap_ids,
    root::{adopt_node_presentation, keep_root_style_shared_with},
    root_entries::{drop_dangling_style_preset_hints, rewrite_retired_root_entries},
};
use crate::document::{
    Block, BlockKind, Chart, Document, FactEntry, Formula, Id, Inline, InlineKind, ListItem, Node,
    NodeKind, Source, TableCell, ValidationLevel, canonical::Parts, content::contents,
    style::remove_background_image,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DraftStep {
    ElementWise,
    Redaction,
    HeadReplacement,
}

#[derive(Debug, Clone, Copy)]
pub struct DraftRewriteContext<'a> {
    pub head: &'a Document,
    pub retired: &'a BTreeSet<Id>,
    pub mapping: &'a IdMapping,
    pub retires_root_style: bool,
    pub attached_connectors: &'a BTreeSet<Id>,
    pub connected_ends: &'a BTreeSet<Id>,
    pub unnamed: &'a BTreeSet<Id>,
    pub clears_all_names: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DraftRewrite {
    pub document: Document,
    pub step: DraftStep,
    pub marker_owners: BTreeSet<Id>,
}

pub fn rewrite_draft(
    stored: &Value,
    context: &DraftRewriteContext<'_>,
    first_step: DraftStep,
) -> DraftRewrite {
    let rewritten = match first_step {
        DraftStep::ElementWise => rewrite_element_wise(stored, context)
            .map(|document| (document, DraftStep::ElementWise))
            .or_else(|| redact_retired_elements(stored, context)),
        DraftStep::Redaction => redact_retired_elements(stored, context),
        DraftStep::HeadReplacement => None,
    };
    let (document, step) = rewritten.map_or_else(
        || (context.head.clone(), DraftStep::HeadReplacement),
        |(document, step)| (adopt_retired_presentation(document, context), step),
    );
    DraftRewrite {
        marker_owners: document.marker_owners(),
        document,
        step,
    }
}

impl DraftRewrite {
    pub fn remove_background(&mut self, media: Id) -> bool {
        let nodes = self.document.nodes_mut();
        let is_shown = nodes.values().any(
            |node| matches!(node.kind, NodeKind::Figure { media: shown, .. } if shown == media),
        );
        if is_shown {
            return false;
        }
        let mut is_removed = false;
        for node in nodes.values_mut() {
            is_removed |= remove_background_image(&mut node.style, media);
        }
        is_removed
    }
}

fn adopt_retired_presentation(draft: Document, context: &DraftRewriteContext<'_>) -> Document {
    let mut parts = draft.into_parts();
    if context.retires_root_style {
        keep_root_style_shared_with(&mut parts, context.head);
        drop_dangling_style_preset_hints(&mut parts);
    }
    rewrite_redacted_connections(&mut parts, context, &replacements(context));
    clear_names(&mut parts.nodes, context.unnamed);
    if context.clears_all_names {
        clear_all_names(&mut parts.nodes);
    }
    Document::from_parts(parts)
}

fn replacements(context: &DraftRewriteContext<'_>) -> HashSet<Id> {
    context
        .retired
        .iter()
        .filter_map(|&id| context.mapping.get(id))
        .collect()
}

fn redact_retired_elements(
    stored: &Value,
    context: &DraftRewriteContext<'_>,
) -> Option<(Document, DraftStep)> {
    let draft = parse_draft(stored.clone(), context.head)?;
    let occurring = draft.positional_ids();
    let targets = context.retired.intersection(&occurring).copied().collect();
    redact_draft(
        &draft,
        &RedactionTargets::Elements(targets),
        context.mapping,
    )
    .ok()
    .map(|document| (document, DraftStep::Redaction))
}

fn rewrite_element_wise(stored: &Value, context: &DraftRewriteContext<'_>) -> Option<Document> {
    let remapped = remap_ids(stored, context.mapping);
    let draft = parse_draft(remapped, context.head)?;
    let mut parts = draft.into_parts();
    let fresh = replacements(context);
    let touched = nodes_holding(&parts.nodes, &fresh);
    clear_names_around(&mut parts, &touched);
    rewrite_retired_elements(&mut parts, context.head, &fresh).ok()?;
    rewrite_retired_root_entries(&mut parts, context.head, &fresh);
    let value = serde_json::to_value(Document::from_parts(parts)).ok()?;
    let document = Document::from_value_with(value, context.head.kind(), ValidationLevel::Draft)
        .ok()?
        .document;
    let remaining = document.positional_ids();
    context.retired.is_disjoint(&remaining).then_some(document)
}

fn parse_draft(value: Value, head: &Document) -> Option<Document> {
    Document::from_value_with(value, head.kind(), ValidationLevel::Draft)
        .ok()
        .map(|validated| validated.document)
}

struct HeadElements<'a> {
    blocks: HashMap<Id, &'a Block>,
    items: HashMap<Id, &'a ListItem>,
    entries: HashMap<Id, &'a FactEntry>,
    cells: HashMap<Id, &'a TableCell>,
    citations: HashMap<Id, &'a Inline>,
}

impl<'a> HeadElements<'a> {
    fn index(head: &'a Document) -> Self {
        let mut elements = Self {
            blocks: HashMap::new(),
            items: HashMap::new(),
            entries: HashMap::new(),
            cells: HashMap::new(),
            citations: HashMap::new(),
        };
        for (&node_id, node) in head.nodes() {
            for content in contents(node_id, node) {
                for inline in content.inlines {
                    if let InlineKind::Citation { id, .. } = &inline.kind {
                        elements.citations.insert(*id, inline);
                    }
                }
            }
            match &node.kind {
                NodeKind::Text { blocks } => {
                    for block in blocks {
                        elements.index_block(block);
                    }
                }
                NodeKind::Facts { entries } => {
                    elements
                        .entries
                        .extend(entries.iter().map(|entry| (entry.id, entry)));
                }
                NodeKind::Table(table) => {
                    elements
                        .cells
                        .extend(table.cells().map(|cell| (cell.id, cell)));
                }
                _ => {}
            }
        }
        elements
    }

    fn index_block(&mut self, block: &'a Block) {
        match &block.kind {
            BlockKind::Paragraph { id, .. } | BlockKind::Quote { id, .. } => {
                self.blocks.insert(*id, block);
            }
            BlockKind::List { id, items, .. } => {
                self.blocks.insert(*id, block);
                self.items.extend(items.iter().map(|item| (item.id, item)));
            }
            BlockKind::Unknown { .. } => {}
        }
    }
}

fn rewrite_retired_elements(
    parts: &mut Parts,
    head: &Document,
    fresh: &HashSet<Id>,
) -> Result<(), RedactError> {
    let overwritten = rewrite_retired_nodes(parts, head, fresh)?;
    let elements = HeadElements::index(head);
    for (id, node) in &mut parts.nodes {
        if !overwritten.contains(id) {
            rewrite_node_elements(node, &elements, fresh);
        }
    }
    for (id, source) in &mut parts.sources {
        if fresh.contains(id) {
            *source = head.sources().get(id).cloned().unwrap_or(Source::Redacted);
        }
    }
    drop_locators_of_redacted_sources(parts);
    Ok(())
}

fn rewrite_redacted_connections(
    parts: &mut Parts,
    context: &DraftRewriteContext<'_>,
    fresh: &HashSet<Id>,
) {
    let head = context.head;
    let is_fresh = |id: Id| fresh.contains(&id);
    let head_markers = head.marker_owners();
    let is_fresh_marker = |id: Id| is_fresh(id) && head_markers.contains(&id);
    let holds_fresh_content = |end: Id| {
        context.connected_ends.contains(&end)
            || holds_retired_content(&parts.nodes, end, is_fresh)
            || holds_retired_content(head.nodes(), end, is_fresh_marker)
    };
    let mut affected: BTreeSet<Id> = find_connections(&parts.nodes, holds_fresh_content)
        .into_iter()
        .collect();
    affected.extend(
        context
            .attached_connectors
            .iter()
            .filter(|id| parts.nodes.contains_key(id)),
    );
    affected.extend(find_connections(head.nodes(), |end| {
        holds_retired_content(head.nodes(), end, is_fresh)
    }));
    clear_names_around(parts, &affected);
    for id in affected {
        let head_connection = head.node(id).and_then(|head_node| match &head_node.kind {
            NodeKind::Connector(head_connector) => Some((head_node, head_connector)),
            _ => None,
        });
        let Some(node) = parts.nodes.get_mut(&id) else {
            continue;
        };
        let NodeKind::Connector(connector) = &mut node.kind else {
            continue;
        };
        match head_connection {
            Some((head_node, head_connector))
                if connector.end_nodes() == head_connector.end_nodes() =>
            {
                connector.describe_like(head_connector);
                node.extra.clone_from(&head_node.extra);
                node.name.clone_from(&head_node.name);
            }
            Some((head_node, head_connector))
                if connector.describes_like(head_connector) && node.extra == head_node.extra =>
            {
                node.name.clone_from(&head_node.name);
            }
            _ => clear_connection(node),
        }
    }
}

fn rewrite_retired_nodes(
    parts: &mut Parts,
    head: &Document,
    fresh: &HashSet<Id>,
) -> Result<HashSet<Id>, RedactError> {
    let containers = layout_containers(parts);
    let retired_nodes: Vec<Id> = parts
        .nodes
        .keys()
        .filter(|id| fresh.contains(id) && **id != parts.root)
        .copied()
        .collect();
    let mut overwritten = HashSet::new();
    let mut removed_connectors = BTreeSet::new();
    for id in retired_nodes {
        let Some(node) = parts.nodes.get(&id) else {
            continue;
        };
        let head_node = head.node(id);
        if let Some(head_node) = head_node
            && node.kind.type_name() == head_node.kind.type_name()
        {
            if let Some(node) = parts.nodes.get_mut(&id) {
                if is_content_node(&node.kind) {
                    node.kind = head_node.kind.clone();
                    overwritten.insert(id);
                }
                adopt_node_presentation(node, head_node);
            }
            continue;
        }
        if matches!(node.kind, NodeKind::Connector(_)) {
            removed_connectors.insert(id);
            continue;
        }
        if matches!(node.kind, NodeKind::Heading { .. }) {
            if let Some(node) = parts.nodes.get_mut(&id) {
                mark_heading(node);
            }
            continue;
        }
        let marker = marker_node(parts, id, &containers)?;
        replace_with_marker(parts, id, marker);
    }
    removed_connectors.extend(find_loose_connectors(parts));
    clear_names_around(parts, &removed_connectors);
    remove_connectors(parts, &removed_connectors);
    Ok(overwritten)
}

fn find_loose_connectors(parts: &Parts) -> Vec<Id> {
    parts
        .nodes
        .iter()
        .filter(|(_, node)| match &node.kind {
            NodeKind::Connector(connector) => connector
                .end_nodes()
                .iter()
                .any(|end| !parts.nodes.contains_key(end)),
            _ => false,
        })
        .map(|(&id, _)| id)
        .collect()
}

fn is_content_node(kind: &NodeKind) -> bool {
    match kind {
        NodeKind::Heading { .. }
        | NodeKind::Text { .. }
        | NodeKind::Figure { .. }
        | NodeKind::Facts { .. }
        | NodeKind::Table(_)
        | NodeKind::Chart(_)
        | NodeKind::Formula(_)
        | NodeKind::Shape { .. }
        | NodeKind::Path(_)
        | NodeKind::Connector(_) => true,
        NodeKind::Article { .. }
        | NodeKind::Profile { .. }
        | NodeKind::Section { .. }
        | NodeKind::Group { .. }
        | NodeKind::Redacted
        | NodeKind::Unknown { .. } => false,
    }
}

fn rewrite_node_elements(node: &mut Node, head: &HeadElements<'_>, fresh: &HashSet<Id>) {
    match &mut node.kind {
        NodeKind::Heading { content } => rewrite_citations(content, head, fresh),
        NodeKind::Text { blocks } => {
            for block in blocks {
                rewrite_block(block, head, fresh);
            }
        }
        NodeKind::Facts { entries } => {
            for entry in entries {
                rewrite_entry(entry, head, fresh);
            }
        }
        NodeKind::Table(table) => {
            rewrite_caption(&mut table.caption, head, fresh);
            for cell in table.cells_mut() {
                rewrite_cell(cell, head, fresh);
            }
        }
        NodeKind::Figure { caption, .. }
        | NodeKind::Chart(Chart { caption, .. })
        | NodeKind::Formula(Formula { caption, .. }) => rewrite_caption(caption, head, fresh),
        NodeKind::Article { .. }
        | NodeKind::Profile { .. }
        | NodeKind::Section { .. }
        | NodeKind::Group { .. }
        | NodeKind::Shape { .. }
        | NodeKind::Path(_)
        | NodeKind::Connector(_)
        | NodeKind::Redacted
        | NodeKind::Unknown { .. } => {}
    }
}

fn rewrite_block(block: &mut Block, head: &HeadElements<'_>, fresh: &HashSet<Id>) {
    match &mut block.kind {
        BlockKind::Paragraph { id, content } => {
            if !fresh.contains(id) {
                rewrite_citations(content, head, fresh);
                return;
            }
            match head
                .blocks
                .get(id)
                .map(|head_block| (&head_block.kind, head_block))
            {
                Some((
                    BlockKind::Paragraph {
                        content: head_content,
                        ..
                    },
                    head_block,
                )) => {
                    *content = head_content.clone();
                    block.extra = head_block.extra.clone();
                }
                _ => {
                    *content = vec![redaction_inline()];
                    block.extra.clear();
                }
            }
        }
        BlockKind::Quote {
            id,
            content,
            attribution,
        } => {
            if fresh.contains(id) {
                *block = head
                    .blocks
                    .get(id)
                    .map_or_else(|| marker_paragraph(*id), |head_block| (*head_block).clone());
                return;
            }
            rewrite_citations(content, head, fresh);
            rewrite_caption(attribution, head, fresh);
        }
        BlockKind::List { id, ordered, items } => {
            let list = *id;
            if fresh.contains(&list) {
                match head.blocks.get(&list) {
                    Some(head_block) if matches!(head_block.kind, BlockKind::List { .. }) => {
                        if let BlockKind::List {
                            ordered: head_ordered,
                            ..
                        } = &head_block.kind
                        {
                            *ordered = *head_ordered;
                        }
                        block.extra = head_block.extra.clone();
                    }
                    _ => {
                        *block = marker_paragraph(list);
                        return;
                    }
                }
            }
            for item in items {
                rewrite_item(item, head, fresh);
            }
        }
        BlockKind::Unknown { .. } => {}
    }
}

fn rewrite_item(item: &mut ListItem, head: &HeadElements<'_>, fresh: &HashSet<Id>) {
    if !fresh.contains(&item.id) {
        rewrite_citations(&mut item.content, head, fresh);
        return;
    }
    match head.items.get(&item.id) {
        Some(head_item) => {
            item.content = head_item.content.clone();
            item.extra = head_item.extra.clone();
        }
        None => {
            item.content = vec![redaction_inline()];
            item.extra.clear();
        }
    }
}

fn rewrite_entry(entry: &mut FactEntry, head: &HeadElements<'_>, fresh: &HashSet<Id>) {
    if !fresh.contains(&entry.id) {
        rewrite_citations(&mut entry.label, head, fresh);
        rewrite_citations(&mut entry.value, head, fresh);
        return;
    }
    match head.entries.get(&entry.id) {
        Some(head_entry) => {
            entry.label = head_entry.label.clone();
            entry.value = head_entry.value.clone();
            entry.extra = head_entry.extra.clone();
        }
        None => {
            entry.label = vec![redaction_inline()];
            entry.value = vec![redaction_inline()];
            entry.extra.clear();
        }
    }
}

fn rewrite_cell(cell: &mut TableCell, head: &HeadElements<'_>, fresh: &HashSet<Id>) {
    if !fresh.contains(&cell.id) {
        rewrite_citations(&mut cell.content, head, fresh);
        return;
    }
    match head.cells.get(&cell.id) {
        Some(head_cell) => {
            cell.content = head_cell.content.clone();
            cell.look = head_cell.look.clone();
        }
        None => redact_cell(cell),
    }
}

fn rewrite_caption(
    caption: &mut Option<Vec<Inline>>,
    head: &HeadElements<'_>,
    fresh: &HashSet<Id>,
) {
    if let Some(caption) = caption {
        rewrite_citations(caption, head, fresh);
    }
}

fn rewrite_citations(content: &mut [Inline], head: &HeadElements<'_>, fresh: &HashSet<Id>) {
    for inline in content {
        if let InlineKind::Citation { id, .. } = &inline.kind
            && fresh.contains(id)
        {
            *inline = head
                .citations
                .get(id)
                .map_or_else(redaction_inline, |head_citation| (*head_citation).clone());
        }
    }
}
