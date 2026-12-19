// SPDX-License-Identifier: AGPL-3.0-only

import {
	BREAKPOINTS,
	canonicalizeFrame,
	mapLayoutContainers,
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
import { boundingRect, type Rect } from './geometry.ts';
import type { Size } from './viewport.svelte.ts';

export const PLACEMENT_GAP = 24;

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

interface Column {
	x: number;
	width: number;
}

interface Container {
	id: NodeId;
	node: DocumentNode;
	members: readonly NodeId[];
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

function findContainer(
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

function listFrames(document: ArticleDocument, container: Container, layout: ResolvedLayout) {
	return container.members.flatMap((id) => {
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
): LayoutPlacement {
	const column = resolveColumn(document, container, layout);
	const occupied = measureOccupiedArea(
		listFrames(document, container, layout).map(({ frame }) => frame)
	);
	const frames = new Map<NodeId, Frame>();
	let y = occupied ? occupied.bottom + PLACEMENT_GAP : column.x;
	let z = occupied ? occupied.topZ + 1 : 0;
	for (const { id, measure } of placed) {
		const { width, height } = measure({ width: column.width, height: Infinity });
		frames.set(id, canonicalizeFrame({ x: column.x, y, width, height, z }));
		y += height + PLACEMENT_GAP;
		z += 1;
	}
	const placedBottom = y - PLACEMENT_GAP;
	if (placedBottom + PLACEMENT_GAP <= layout.height) return { frames, height: layout.height };
	const margin = occupied ? Math.max(layout.height - occupied.bottom, PLACEMENT_GAP) : column.x;
	return { frames, height: Math.ceil(placedBottom + margin) };
}

function keepInside(start: number, size: number, limit: number): number {
	return Math.max(Math.min(start, limit - size), 0);
}

function placeWithin(
	document: ArticleDocument,
	container: Container,
	layout: ResolvedLayout,
	placed: readonly PlacedNode[],
	area: Rect | undefined
): LayoutPlacement {
	const occupied = measureOccupiedArea(
		listFrames(document, container, layout).map(({ frame }) => frame)
	);
	const frames = new Map<NodeId, Frame>();
	let z = occupied ? occupied.topZ + 1 : 0;
	let { height } = layout;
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
		height = Math.max(height, Math.ceil(y + size.height));
		z += 1;
	}
	return { frames, height };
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
	return {
		label: insertion.label,
		operations: [insert, ...growLayouts(container.node, container.id, placements)]
	};
}
