// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import Heading1 from '@lucide/svelte/icons/heading-1';
import Heading2 from '@lucide/svelte/icons/heading-2';
import Heading3 from '@lucide/svelte/icons/heading-3';
import Heading4 from '@lucide/svelte/icons/heading-4';
import Heading5 from '@lucide/svelte/icons/heading-5';
import Heading6 from '@lucide/svelte/icons/heading-6';
import {
	mapLayoutContainers,
	resolveLayout,
	type ResolvedLayout
} from '#lib/features/documents/layout.ts';
import { isDecorative, isKnownNode, type DocumentTree } from '#lib/features/documents/tree.ts';
import {
	deriveHeadingLevels,
	findSectionHeading,
	type HeadingLevel
} from '#lib/features/documents/headings.ts';
import type { ArticleDocument, Breakpoint, NodeId } from '#lib/features/documents/types.ts';
import { listStackingOrder } from '../canvas/layers.ts';
import { carriesLayerFields, mapLayerLocks } from '../canvas/locks.ts';
import type { LayerView } from '../session/studio-preferences.ts';
import {
	describeNode,
	isUneditable,
	resolveElement,
	resolveElementIcon,
	type EditorMode,
	type ElementIcon
} from '../elements/registry.ts';
import type { LayerNote, LayerRow, StackPlace } from './types.ts';

export interface LayerRowOptions {
	collapsed: ReadonlySet<NodeId>;
	query: string;
	breakpoint: Breakpoint;
	view: LayerView;
}

type ChildMap = ReadonlyMap<NodeId, readonly NodeId[]>;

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

function describeContainer(document: ArticleDocument, tree: DocumentTree, id: NodeId): string {
	const headingId = findSectionHeading(document, tree, id);
	if (headingId === undefined) return describeNode(document.nodes[id]);
	return describeNode(document.nodes[headingId]);
}

export function readLayerName(document: ArticleDocument, id: NodeId): string | undefined {
	const node = document.nodes[id];
	const name: unknown = node.name;
	return carriesLayerFields(node) && typeof name === 'string' && name.trim() !== ''
		? name
		: undefined;
}

function labelLayer(
	document: ArticleDocument,
	tree: DocumentTree,
	levels: ReadonlyMap<NodeId, HeadingLevel>,
	id: NodeId
): LayerLabels {
	const node = document.nodes[id];
	const definition = resolveElement(node);
	const name = readLayerName(document, id);
	const level = node.type === 'heading' ? levels.get(id) : undefined;
	if (level !== undefined) {
		return {
			label: name ?? (level === 1 ? m.studio_layer_title() : definition.label),
			typeLabel: m.studio_layer_heading_level({ label: definition.label, level }),
			icon: HEADING_ICONS[level]
		};
	}
	const container = node.type === 'article' || node.type === 'profile' || node.type === 'section';
	return {
		label:
			name ?? (container ? describeContainer(document, tree, id) : describeNode(node, document)),
		typeLabel: definition.label,
		icon: resolveElementIcon(node)
	};
}

function noteLayer(document: ArticleDocument, id: NodeId): LayerNote | undefined {
	const node = document.nodes[id];
	if (!isKnownNode(node)) {
		return { label: m.studio_layer_unknown_label(), detail: m.studio_layer_unknown_detail() };
	}
	return isDecorative(node)
		? { label: m.studio_layer_decorative_label(), detail: m.studio_layer_decorative_detail() }
		: undefined;
}

function splitQuery(query: string): string[] {
	return query.toLowerCase().split(/\s+/).filter(Boolean);
}

function collectMatches(
	document: ArticleDocument,
	tree: DocumentTree,
	children: ChildMap,
	levels: ReadonlyMap<NodeId, HeadingLevel>,
	terms: readonly string[]
): Set<NodeId> {
	const visible = new Set<NodeId>();

	function visit(id: NodeId): boolean {
		const { label, typeLabel } = labelLayer(document, tree, levels, id);
		const text =
			`${label} ${describeNode(document.nodes[id], document)} ${typeLabel}`.toLowerCase();
		let matched = terms.every((term) => text.includes(term));
		for (const childId of children.get(id) ?? []) {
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

interface Stacking {
	places: ReadonlyMap<NodeId, StackPlace>;
	children: ChildMap;
	editable: ReadonlySet<NodeId>;
}

function listLayoutContainers(document: ArticleDocument, tree: DocumentTree): NodeId[] {
	return tree.order.filter((id) => id === tree.root || document.nodes[id].type === 'group');
}

function readStacking(
	document: ArticleDocument,
	tree: DocumentTree,
	breakpoint: Breakpoint
): Stacking {
	const containers = mapLayoutContainers(document, tree);
	const places = new Map<NodeId, StackPlace>();
	const children = new Map<NodeId, NodeId[]>();
	const editable = new Set<NodeId>();
	for (const containerId of listLayoutContainers(document, tree)) {
		const members = tree.order.filter(
			(id) => containers.get(id) === containerId && document.nodes[id].type !== 'section'
		);
		const layout: ResolvedLayout | undefined = resolveLayout(
			document.nodes[containerId],
			breakpoint
		);
		const stacked = layout
			? listStackingOrder(document, tree, layout, new Set(members)).reverse()
			: [];
		stacked.forEach((id, index) => places.set(id, { position: index + 1, count: stacked.length }));
		children.set(containerId, [...stacked, ...members.filter((id) => !places.has(id))]);
		if (layout?.source === breakpoint) editable.add(containerId);
	}
	return { places, children, editable };
}

export function listLayerRows(
	document: ArticleDocument,
	tree: DocumentTree,
	mode: EditorMode,
	options: LayerRowOptions
): LayerRow[] {
	const levels = deriveHeadingLevels(document, tree);
	const locks = mapLayerLocks(document, tree);
	const containers = mapLayoutContainers(document, tree);
	const stacking = readStacking(document, tree, options.breakpoint);
	const childMap = options.view === 'stacking' ? stacking.children : tree.children;
	const terms = splitQuery(options.query);
	const matches =
		terms.length > 0 ? collectMatches(document, tree, childMap, levels, terms) : undefined;
	const rows: LayerRow[] = [];

	const isVisible = (id: NodeId) => !matches || matches.has(id);

	function visit(id: NodeId, depth: number, parentId: NodeId | undefined, place: RowPlace) {
		const childIds = (childMap.get(id) ?? []).filter(isVisible);
		const expanded = childIds.length > 0 && (matches !== undefined || !options.collapsed.has(id));
		const containerId = containers.get(id);
		rows.push({
			id,
			...labelLayer(document, tree, levels, id),
			uneditable: isUneditable(document.nodes[id], mode),
			lock: locks.get(id),
			lockable: carriesLayerFields(document.nodes[id]),
			note: noteLayer(document, id),
			depth,
			parentId,
			containerId,
			stack: stacking.places.get(id),
			stackEditable: containerId !== undefined && stacking.editable.has(containerId),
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

function isSameStackPlace(previous: StackPlace | undefined, next: StackPlace | undefined) {
	return previous?.position === next?.position && previous?.count === next?.count;
}

function isSameRow(previous: LayerRow, next: LayerRow): boolean {
	return (Object.keys(next) as (keyof LayerRow)[]).every((key) =>
		key === 'stack' ? isSameStackPlace(previous.stack, next.stack) : previous[key] === next[key]
	);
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
