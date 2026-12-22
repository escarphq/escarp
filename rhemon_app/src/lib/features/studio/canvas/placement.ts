// SPDX-License-Identifier: AGPL-3.0-only

import {
	BREAKPOINTS,
	canonicalizeFrame,
	mapLayoutContainers,
	resolveFrame,
	resolveLayout,
	type ResolvedLayout
} from '#lib/features/documents/layout.ts';
import { type InsertNodeOperation, type Transaction } from '#lib/features/documents/operations.ts';
import {
	buildDocumentTree,
	isDecorative,
	type DocumentTree
} from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	Breakpoint,
	DocumentNode,
	Frame,
	Frames,
	NodeId
} from '#lib/features/documents/types.ts';
import { resolveElement } from '../elements/registry.ts';
import { findDocumentEnd, PLACEMENT_GAP } from './document-end.ts';
import type { Rect } from './geometry.ts';
import { readLayer } from './layers.ts';
import type { Size } from './viewport.svelte.ts';

export interface PlacedNode {
	id: NodeId;
	measure: (available: Size) => Size;
}

export interface InsertionTarget {
	containerId: NodeId;
	position?: { breakpoint: Breakpoint; area: Rect };
}

export interface Insertion {
	label: string;
	nodeId: NodeId;
	nodes: Readonly<Record<NodeId, DocumentNode>>;
	placed: readonly PlacedNode[];
}

export interface Column {
	x: number;
	width: number;
}

export interface Container {
	id: NodeId;
	node: DocumentNode;
	members: readonly NodeId[];
}

type LayoutFrames = Map<NodeId, Frame>;

export function listOwnLayouts(container: DocumentNode): ResolvedLayout[] {
	return BREAKPOINTS.flatMap((breakpoint) => {
		const layout = resolveLayout(container, breakpoint);
		return layout?.source === breakpoint ? [layout] : [];
	});
}

export function findContainer(
	document: ArticleDocument,
	tree: DocumentTree,
	id: NodeId | undefined
): Container | undefined {
	if (id === undefined || !Object.hasOwn(document.nodes, id)) return undefined;
	const containers = mapLayoutContainers(document, tree);
	return {
		id,
		node: document.nodes[id],
		members: tree.order.filter((member) => containers.get(member) === id)
	};
}

export function listFrames(
	document: ArticleDocument,
	container: Container,
	layout: ResolvedLayout
) {
	return container.members.flatMap((id) => {
		const node = document.nodes[id];
		if (!resolveElement(node).placeable) return [];
		const frame = resolveFrame(node.frames as Frames | undefined, layout);
		return frame ? [{ id, node, frame }] : [];
	});
}

export function findNextZ(
	document: ArticleDocument,
	container: Container,
	layout: ResolvedLayout
): number {
	const stacked = container.members.flatMap((id) => readLayer(document.nodes[id], layout) ?? []);
	return stacked.length === 0 ? 0 : Math.max(...stacked) + 1;
}

export function resolveColumn(
	document: ArticleDocument,
	container: Container,
	layout: ResolvedLayout
): Column {
	const frames = listFrames(document, container, layout);
	const [titleId] = container.members;
	const anchor =
		frames.find(({ id }) => id === titleId) ?? frames.find(({ node }) => !isDecorative(node));
	if (!anchor) {
		return { x: PLACEMENT_GAP, width: Math.max(layout.width - 2 * PLACEMENT_GAP, 1) };
	}
	const x = Math.min(Math.max(anchor.frame.x, 0), layout.width - 1);
	return { x, width: Math.min(anchor.frame.width, layout.width - x) };
}

function placeBelow(
	document: ArticleDocument,
	container: Container,
	layout: ResolvedLayout,
	placed: readonly PlacedNode[]
): LayoutFrames {
	const column = resolveColumn(document, container, layout);
	const end = findDocumentEnd(document, container.id, layout);
	const frames: LayoutFrames = new Map();
	let y = end === undefined ? column.x : end + PLACEMENT_GAP;
	let z = findNextZ(document, container, layout);
	for (const { id, measure } of placed) {
		const { width, height } = measure({ width: column.width, height: Infinity });
		frames.set(id, canonicalizeFrame({ x: column.x, y, width, height, z }));
		y += height + PLACEMENT_GAP;
		z += 1;
	}
	return frames;
}

export function keepInside(start: number, size: number, limit: number): number {
	return Math.max(Math.min(start, limit - size), 0);
}

function placeWithin(
	document: ArticleDocument,
	container: Container,
	layout: ResolvedLayout,
	placed: readonly PlacedNode[],
	area: Rect | undefined
): LayoutFrames {
	const frames: LayoutFrames = new Map();
	let z = findNextZ(document, container, layout);
	for (const { id, measure } of placed) {
		const size = area ?? measure(layout);
		const x = keepInside(area?.x ?? (layout.width - size.width) / 2, size.width, layout.width);
		const y = Math.max(area?.y ?? (layout.height - size.height) / 2, 0);
		frames.set(
			id,
			canonicalizeFrame({
				x: Math.round(x),
				y: Math.round(y),
				width: Math.round(Math.min(size.width, layout.width)),
				height: Math.round(size.height),
				z
			})
		);
		z += 1;
	}
	return frames;
}

export function placeInContainer(
	document: ArticleDocument,
	container: Container,
	layout: ResolvedLayout,
	placed: readonly PlacedNode[]
): ReadonlyMap<NodeId, Frame> {
	return container.id === document.root
		? placeBelow(document, container, layout, placed)
		: placeWithin(document, container, layout, placed, undefined);
}

function attachFrames(
	insertion: Insertion,
	placements: ReadonlyMap<ResolvedLayout, LayoutFrames>
): Record<NodeId, DocumentNode> {
	const nodes: Record<NodeId, DocumentNode> = { ...insertion.nodes };
	for (const { id } of insertion.placed) {
		const frames: Frames = {};
		for (const [layout, placement] of placements) {
			const frame = placement.get(id);
			if (frame) frames[layout.source] = frame;
		}
		if (Object.keys(frames).length > 0) nodes[id] = { ...nodes[id], frames };
	}
	return nodes;
}

export function placeInsertion(
	document: ArticleDocument,
	insertion: Insertion,
	target?: InsertionTarget
): Transaction {
	const tree = buildDocumentTree(document);
	const wanted = findContainer(document, tree, target?.containerId);
	const container = wanted ?? findContainer(document, tree, tree.root);
	if (!container) return { label: insertion.label, operations: [] };
	const position = wanted && target?.position;
	const placements = new Map(
		listOwnLayouts(container.node).map((layout) => {
			const area = layout.source === position?.breakpoint ? position.area : undefined;
			const within = area !== undefined || container.id !== tree.root;
			const placement = within
				? placeWithin(document, container, layout, insertion.placed, area)
				: placeBelow(document, container, layout, insertion.placed);
			return [layout, placement];
		})
	);
	const children: unknown = container.node.children;
	const insert: InsertNodeOperation = {
		type: 'insertNode',
		parentId: container.id,
		index: Array.isArray(children) ? children.length : 0,
		nodeId: insertion.nodeId,
		nodes: attachFrames(insertion, placements)
	};
	return { label: insertion.label, operations: [insert] };
}
