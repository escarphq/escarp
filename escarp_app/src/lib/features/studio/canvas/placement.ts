// SPDX-License-Identifier: AGPL-3.0-only

import {
	BREAKPOINTS,
	canonicalizeFrame,
	readLayouts,
	resolveFrame,
	resolveLayout,
	type ResolvedLayout
} from '#lib/features/documents/layout.ts';
import {
	setNodeField,
	type InsertNodeOperation,
	type Operation,
	type Transaction
} from '#lib/features/documents/operations.ts';
import { buildDocumentTree, type DocumentTree } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	DocumentNode,
	Frame,
	Frames,
	NodeId
} from '#lib/features/documents/types.ts';
import { resolveElement } from '../elements/registry.ts';
import { boundingRect } from './geometry.ts';

export const PLACEMENT_GAP = 24;

export interface PlacedNode {
	id: NodeId;
	height: number;
}

export interface Insertion {
	label: string;
	nodeId: NodeId;
	nodes: Readonly<Record<NodeId, DocumentNode>>;
	placed: readonly PlacedNode[];
}

interface Column {
	x: number;
	width: number;
}

interface OccupiedArea {
	bottom: number;
	topZ: number;
}

interface LayoutPlacement {
	frames: Map<NodeId, Frame>;
	height: number;
}

function listOwnLayouts(container: DocumentNode): ResolvedLayout[] {
	return BREAKPOINTS.flatMap((breakpoint) => {
		const layout = resolveLayout(container, breakpoint);
		return layout?.source === breakpoint ? [layout] : [];
	});
}

function listFrames(document: ArticleDocument, tree: DocumentTree, layout: ResolvedLayout) {
	return tree.order.flatMap((id) => {
		const node = document.nodes[id];
		if (!resolveElement(node).placeable) return [];
		const frame = resolveFrame(node.frames as Frames | undefined, layout);
		return frame ? [{ id, node, frame }] : [];
	});
}

function measureOccupiedArea(frames: readonly Frame[]): OccupiedArea | undefined {
	if (frames.length === 0) return undefined;
	let bottom = -Infinity;
	let topZ = -Infinity;
	for (const frame of frames) {
		const bounds = boundingRect({ ...frame, rotation: frame.rotation ?? 0 });
		bottom = Math.max(bottom, Math.round(bounds.y + bounds.height));
		topZ = Math.max(topZ, frame.z);
	}
	return { bottom, topZ };
}

function resolveColumn(
	document: ArticleDocument,
	tree: DocumentTree,
	layout: ResolvedLayout
): Column {
	const frames = listFrames(document, tree, layout);
	const titleId = tree.root === undefined ? undefined : tree.children.get(tree.root)?.[0];
	const anchor =
		frames.find(({ id }) => id === titleId) ?? frames.find(({ node }) => node.type !== 'shape');
	if (!anchor) {
		return { x: PLACEMENT_GAP, width: Math.max(layout.width - 2 * PLACEMENT_GAP, 1) };
	}
	const x = Math.min(Math.max(anchor.frame.x, 0), layout.width - 1);
	return { x, width: Math.min(anchor.frame.width, layout.width - x) };
}

function placeInLayout(
	document: ArticleDocument,
	tree: DocumentTree,
	layout: ResolvedLayout,
	placed: readonly PlacedNode[]
): LayoutPlacement {
	const column = resolveColumn(document, tree, layout);
	const occupied = measureOccupiedArea(
		listFrames(document, tree, layout).map(({ frame }) => frame)
	);
	const frames = new Map<NodeId, Frame>();
	let y = occupied ? occupied.bottom + PLACEMENT_GAP : column.x;
	let z = occupied ? occupied.topZ + 1 : 0;
	for (const { id, height } of placed) {
		frames.set(id, canonicalizeFrame({ x: column.x, y, width: column.width, height, z }));
		y += height + PLACEMENT_GAP;
		z += 1;
	}
	const placedBottom = y - PLACEMENT_GAP;
	if (placedBottom + PLACEMENT_GAP <= layout.height) return { frames, height: layout.height };
	const margin = occupied ? Math.max(layout.height - occupied.bottom, PLACEMENT_GAP) : column.x;
	return { frames, height: Math.ceil(placedBottom + margin) };
}

function attachFrames(
	insertion: Insertion,
	placements: ReadonlyMap<ResolvedLayout, LayoutPlacement>
): Record<NodeId, DocumentNode> {
	const nodes: Record<NodeId, DocumentNode> = { ...insertion.nodes };
	for (const { id } of insertion.placed) {
		const frames: Frames = {};
		for (const [layout, placement] of placements) {
			const frame = placement.frames.get(id);
			if (frame) frames[layout.source] = frame;
		}
		if (Object.keys(frames).length > 0) nodes[id] = { ...nodes[id], frames };
	}
	return nodes;
}

function growLayouts(
	container: DocumentNode,
	containerId: NodeId,
	placements: ReadonlyMap<ResolvedLayout, LayoutPlacement>
): Operation[] {
	const layouts = readLayouts(container);
	if (!layouts) return [];
	const grown: Record<string, unknown> = { ...layouts };
	let changed = false;
	for (const [layout, placement] of placements) {
		if (placement.height <= layout.height) continue;
		grown[layout.source] = { ...layouts[layout.source], height: placement.height };
		changed = true;
	}
	return changed ? [setNodeField(containerId, 'layouts', grown)] : [];
}

export function placeInsertion(document: ArticleDocument, insertion: Insertion): Transaction {
	const tree = buildDocumentTree(document);
	const containerId = tree.root;
	if (containerId === undefined) return { label: insertion.label, operations: [] };
	const container = document.nodes[containerId];
	const placements = new Map(
		listOwnLayouts(container).map((layout) => [
			layout,
			placeInLayout(document, tree, layout, insertion.placed)
		])
	);
	const children: unknown = container.children;
	const insert: InsertNodeOperation = {
		type: 'insertNode',
		parentId: containerId,
		index: Array.isArray(children) ? children.length : 0,
		nodeId: insertion.nodeId,
		nodes: attachFrames(insertion, placements)
	};
	return {
		label: insertion.label,
		operations: [insert, ...growLayouts(container, containerId, placements)]
	};
}
