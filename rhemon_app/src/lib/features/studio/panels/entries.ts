// SPDX-License-Identifier: AGPL-3.0-only

import Heading1 from '@lucide/svelte/icons/heading-1';
import Heading2 from '@lucide/svelte/icons/heading-2';
import Heading3 from '@lucide/svelte/icons/heading-3';
import Heading4 from '@lucide/svelte/icons/heading-4';
import Heading5 from '@lucide/svelte/icons/heading-5';
import Heading6 from '@lucide/svelte/icons/heading-6';
import { isDecorative, isKnownNode, type DocumentTree } from '#lib/features/documents/tree.ts';
import {
	deriveHeadingLevels,
	findSectionHeading,
	type HeadingLevel
} from '#lib/features/documents/headings.ts';
import type { ArticleDocument, NodeId } from '#lib/features/documents/types.ts';
import {
	describeNode,
	isLocked,
	resolveElement,
	resolveElementIcon,
	type EditorMode,
	type ElementIcon
} from '../elements/registry.ts';
import type { LayerNote, LayerRow } from './types.ts';

export interface LayerRowOptions {
	collapsed: ReadonlySet<NodeId>;
	query: string;
}

interface LayerLabels {
	label: string;
	typeLabel: string;
	icon: ElementIcon;
}

const HEADING_ICONS: Readonly<Record<HeadingLevel, ElementIcon>> = {
	1: Heading1,
	2: Heading2,
	3: Heading3,
	4: Heading4,
	5: Heading5,
	6: Heading6
};

const DECORATIVE_NOTE: LayerNote = {
	label: 'Decorative',
	detail: 'Decorative, outside the reading order.'
};

const UNKNOWN_NOTE: LayerNote = {
	label: 'Unknown',
	detail: 'Studio does not know this element type and keeps it unchanged.'
};

const TITLE_LABEL = 'Title';

function describeContainer(document: ArticleDocument, tree: DocumentTree, id: NodeId): string {
	const headingId = findSectionHeading(document, tree, id);
	if (headingId === undefined) return describeNode(document.nodes[id]);
	return describeNode(document.nodes[headingId]);
}

function labelLayer(
	document: ArticleDocument,
	tree: DocumentTree,
	levels: ReadonlyMap<NodeId, HeadingLevel>,
	id: NodeId
): LayerLabels {
	const node = document.nodes[id];
	const definition = resolveElement(node);
	const level = node.type === 'heading' ? levels.get(id) : undefined;
	if (level !== undefined) {
		return {
			label: level === 1 ? TITLE_LABEL : definition.label,
			typeLabel: `${definition.label} level ${level}`,
			icon: HEADING_ICONS[level]
		};
	}
	const container = node.type === 'article' || node.type === 'profile' || node.type === 'section';
	return {
		label: container ? describeContainer(document, tree, id) : describeNode(node),
		typeLabel: definition.label,
		icon: resolveElementIcon(node)
	};
}

function noteLayer(document: ArticleDocument, id: NodeId): LayerNote | undefined {
	const node = document.nodes[id];
	if (!isKnownNode(node)) return UNKNOWN_NOTE;
	return isDecorative(node) ? DECORATIVE_NOTE : undefined;
}

function splitQuery(query: string): string[] {
	return query.toLowerCase().split(/\s+/).filter(Boolean);
}

function collectMatches(
	document: ArticleDocument,
	tree: DocumentTree,
	levels: ReadonlyMap<NodeId, HeadingLevel>,
	terms: readonly string[]
): Set<NodeId> {
	const visible = new Set<NodeId>();

	function visit(id: NodeId): boolean {
		const { label, typeLabel } = labelLayer(document, tree, levels, id);
		const text = `${label} ${describeNode(document.nodes[id])} ${typeLabel}`.toLowerCase();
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

interface RowPlace {
	position: number;
	siblings: number;
}

export function listLayerRows(
	document: ArticleDocument,
	tree: DocumentTree,
	mode: EditorMode,
	options: LayerRowOptions
): LayerRow[] {
	const levels = deriveHeadingLevels(document, tree);
	const terms = splitQuery(options.query);
	const matches = terms.length > 0 ? collectMatches(document, tree, levels, terms) : undefined;
	const rows: LayerRow[] = [];

	const isVisible = (id: NodeId) => !matches || matches.has(id);

	function visit(id: NodeId, depth: number, parentId: NodeId | undefined, place: RowPlace) {
		const childIds = (tree.children.get(id) ?? []).filter(isVisible);
		const expanded = childIds.length > 0 && (matches !== undefined || !options.collapsed.has(id));
		rows.push({
			id,
			...labelLayer(document, tree, levels, id),
			locked: isLocked(document.nodes[id], mode),
			note: noteLayer(document, id),
			depth,
			parentId,
			...place,
			hasChildren: childIds.length > 0,
			expanded
		});
		if (!expanded) return;
		childIds.forEach((childId, index) =>
			visit(childId, depth + 1, id, { position: index + 1, siblings: childIds.length })
		);
	}

	if (tree.root !== undefined && isVisible(tree.root)) {
		visit(tree.root, 0, undefined, { position: 1, siblings: 1 });
	}
	return rows;
}

function isSameRow(previous: LayerRow, next: LayerRow): boolean {
	return (Object.keys(next) as (keyof LayerRow)[]).every((key) => previous[key] === next[key]);
}

export function reuseLayerRows(previous: readonly LayerRow[], next: LayerRow[]): LayerRow[] {
	const previousById = new Map(previous.map((row) => [row.id, row]));
	return next.map((row) => {
		const kept = previousById.get(row.id);
		return kept && isSameRow(kept, row) ? kept : row;
	});
}

export function listSelectionDescendants(
	rows: readonly LayerRow[],
	selectedIds: ReadonlySet<NodeId>
): Set<NodeId> {
	const descendants = new Set<NodeId>();
	for (const row of rows) {
		const { parentId } = row;
		if (parentId === undefined) continue;
		if (selectedIds.has(parentId) || descendants.has(parentId)) descendants.add(row.id);
	}
	return descendants;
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
