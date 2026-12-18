// SPDX-License-Identifier: AGPL-3.0-only

import { findSectionHeading } from '#lib/features/documents/headings.ts';
import type { DocumentTree } from '#lib/features/documents/tree.ts';
import type { ArticleDocument, DocumentNode, NodeId } from '#lib/features/documents/types.ts';
import { describeNode, isLocked, resolveElement, type EditorMode } from '../elements/registry.ts';
import type { ElementEntry, LayerRow } from './types.ts';

export interface LayerRowOptions {
	collapsed: ReadonlySet<NodeId>;
	query: string;
}

export function createElementEntry(id: NodeId, node: DocumentNode, mode: EditorMode): ElementEntry {
	const definition = resolveElement(node);
	return {
		id,
		label: describeNode(node),
		typeLabel: definition.label,
		icon: definition.icon,
		locked: isLocked(node, mode)
	};
}

function describeLayer(document: ArticleDocument, tree: DocumentTree, id: NodeId): string {
	const node = document.nodes[id];
	if (node.type !== 'section') return describeNode(node);
	const headingId = findSectionHeading(document, tree, id);
	return headingId === undefined ? describeNode(node) : describeNode(document.nodes[headingId]);
}

function splitQuery(query: string): string[] {
	return query.toLowerCase().split(/\s+/).filter(Boolean);
}

function collectMatches(
	document: ArticleDocument,
	tree: DocumentTree,
	terms: readonly string[]
): Set<NodeId> {
	const visible = new Set<NodeId>();

	function visit(id: NodeId): boolean {
		const node = document.nodes[id];
		const text = `${describeLayer(document, tree, id)} ${resolveElement(node).label}`.toLowerCase();
		let matched = terms.every((term) => text.includes(term));
		for (const childId of tree.children.get(id) ?? []) {
			if (visit(childId)) matched = true;
		}
		if (matched) visible.add(id);
		return matched;
	}

	if (tree.root !== undefined) visit(tree.root);
	return visible;
}

export function listLayerRows(
	document: ArticleDocument,
	tree: DocumentTree,
	mode: EditorMode,
	options: LayerRowOptions
): LayerRow[] {
	const terms = splitQuery(options.query);
	const matches = terms.length > 0 ? collectMatches(document, tree, terms) : undefined;
	const rows: LayerRow[] = [];

	const isVisible = (id: NodeId) => !matches || matches.has(id);

	function visit(id: NodeId, depth: number, parentId: NodeId | undefined, siblings: NodeId[]) {
		const childIds = (tree.children.get(id) ?? []).filter(isVisible);
		const expanded = childIds.length > 0 && (matches !== undefined || !options.collapsed.has(id));
		rows.push({
			...createElementEntry(id, document.nodes[id], mode),
			label: describeLayer(document, tree, id),
			depth,
			parentId,
			position: siblings.indexOf(id) + 1,
			siblings: siblings.length,
			hasChildren: childIds.length > 0,
			expanded
		});
		if (!expanded) return;
		for (const childId of childIds) visit(childId, depth + 1, id, childIds);
	}

	if (tree.root !== undefined && isVisible(tree.root)) visit(tree.root, 0, undefined, [tree.root]);
	return rows;
}

export function listAncestors(tree: DocumentTree, id: NodeId): NodeId[] {
	const parents = new Map<NodeId, NodeId>();
	for (const [parentId, childIds] of tree.children) {
		for (const childId of childIds) parents.set(childId, parentId);
	}
	const ancestors: NodeId[] = [];
	for (let current = parents.get(id); current !== undefined; current = parents.get(current)) {
		ancestors.push(current);
	}
	return ancestors;
}
