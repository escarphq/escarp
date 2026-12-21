// SPDX-License-Identifier: AGPL-3.0-only

import {
	canonicalizeFrame,
	resolveLayout,
	type ResolvedLayout
} from '#lib/features/documents/layout.ts';
import { resolveConnectorLayer } from '#lib/features/documents/connectors.ts';
import { MAX_FRAME_SIZE, MAX_FRAME_Z } from '#lib/features/documents/limits.ts';
import { buildDocumentTree } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	Breakpoint,
	DocumentNode,
	Frame,
	Frames,
	NodeId
} from '#lib/features/documents/types.ts';
import { findCanvas } from '../core/document-height.ts';
import { findDocumentEnd, PLACEMENT_GAP } from '../canvas/document-end.ts';
import { boundingRect, unionRects, type Point, type Rect } from '../canvas/geometry.ts';
import {
	findContainer,
	findNextZ,
	keepInside,
	listFrames,
	listOwnLayouts,
	resolveColumn,
	type Column,
	type Container
} from '../canvas/placement.ts';
import type { Arrangement, ClipboardContent } from './clipboard-content.ts';

export interface PastedPlacement {
	frames: ReadonlyMap<NodeId, Frames>;
	connectorLayers: ReadonlyMap<NodeId, number>;
}

const CASCADE_OFFSET = 16;

const SIMILAR_BREAKPOINTS: Readonly<Record<Breakpoint, readonly Breakpoint[]>> = {
	compact: ['compact', 'medium', 'wide'],
	medium: ['medium', 'wide', 'compact'],
	wide: ['wide', 'medium', 'compact']
};

const PROPORTIONAL_TYPES: ReadonlySet<string> = new Set([
	'shape',
	'path',
	'figure',
	'chart',
	'formula'
]);

type PlacedFrames = ReadonlyMap<NodeId, Frame>;

interface Similarity {
	sameDocument: boolean;
	sameBreakpoint: boolean;
	sameWidth: boolean;
}

function isProportional(node: DocumentNode, { source }: ResolvedLayout): boolean {
	if (node.type === 'group') return resolveLayout(node, source) !== undefined;
	return PROPORTIONAL_TYPES.has(node.type);
}

function measureBounds(frames: Iterable<Frame>): Rect {
	const rects = [...frames].map((frame) =>
		boundingRect({ ...frame, rotation: frame.rotation ?? 0 })
	);
	return unionRects(rects) ?? { x: 0, y: 0, width: 0, height: 0 };
}

function moveFrames(frames: PlacedFrames, offset: Point): PlacedFrames {
	return new Map(
		[...frames].map(([id, frame]) => [
			id,
			{ ...frame, x: frame.x + offset.x, y: frame.y + offset.y }
		])
	);
}

function scaleFrames(frames: PlacedFrames, factor: number): PlacedFrames {
	return new Map(
		[...frames].map(([id, frame]) => [
			id,
			{
				...frame,
				x: frame.x * factor,
				y: frame.y * factor,
				width: Math.max(frame.width * factor, 1),
				height: Math.max(frame.height * factor, 1)
			}
		])
	);
}

function stackFrames(
	frames: PlacedFrames,
	nodes: ClipboardContent['nodes'],
	layout: ResolvedLayout,
	column: Column
): PlacedFrames {
	const stacked = new Map<NodeId, Frame>();
	let y = 0;
	for (const [id, frame] of frames) {
		const width = Math.min(frame.width, column.width);
		const factor = width / frame.width;
		const height = isProportional(nodes[id], layout)
			? Math.max(frame.height * factor, 1)
			: Math.min(frame.height / factor, MAX_FRAME_SIZE);
		const sized = { ...frame, x: column.x, y: 0, width, height };
		const bounds = measureBounds([sized]);
		stacked.set(id, { ...sized, y: y - bounds.y });
		y += bounds.height + PLACEMENT_GAP;
	}
	return stacked;
}

function placeTop(
	document: ArticleDocument,
	{ id }: Container,
	layout: ResolvedLayout,
	bounds: Rect,
	{ sameDocument, sameBreakpoint, sameWidth }: Similarity
): number {
	const canvas = findCanvas(document, id, layout.source);
	const onCanvas = bounds.y < (canvas?.height ?? layout.height);
	const comparable = sameDocument && sameBreakpoint && onCanvas;
	if (comparable && sameWidth) return bounds.y;
	if (id !== document.root) return keepInside(bounds.y, bounds.height, layout.height);
	if (comparable) return Math.max(bounds.y, 0);
	return (findDocumentEnd(document, id, layout) ?? 0) + PLACEMENT_GAP;
}

function avoidCovering(frames: PlacedFrames, occupied: readonly Frame[]): PlacedFrames {
	const [first] = frames.values();
	const spots = new Set(occupied.map(({ x, y }) => `${x} ${y}`));
	let offset = 0;
	while (spots.has(`${Math.round(first.x) + offset} ${Math.round(first.y) + offset}`)) {
		offset += CASCADE_OFFSET;
	}
	return moveFrames(frames, { x: offset, y: offset });
}

function fitFrames(
	frames: PlacedFrames,
	nodes: ClipboardContent['nodes'],
	layout: ResolvedLayout,
	column: Column,
	{ sameBreakpoint, sameWidth }: Similarity
): PlacedFrames {
	const { width } = measureBounds(frames.values());
	if (width <= layout.width || (sameBreakpoint && sameWidth)) return frames;
	const scalable =
		sameBreakpoint || [...frames.keys()].every((id) => isProportional(nodes[id], layout));
	return scalable
		? scaleFrames(frames, layout.width / width)
		: stackFrames(frames, nodes, layout, column);
}

function placeInLayout(
	document: ArticleDocument,
	container: Container,
	layout: ResolvedLayout,
	{ origin, roots, nodes }: ClipboardContent,
	arrangement: Arrangement,
	sameBreakpoint: boolean
): PlacedFrames {
	const copied: PlacedFrames = new Map(
		roots.filter((id) => nodes[id].type !== 'connector').map((id) => [id, arrangement.frames[id]])
	);
	const similarity = {
		sameDocument: origin === document.root,
		sameBreakpoint,
		sameWidth: arrangement.width === layout.width
	};
	const column = resolveColumn(document, container, layout);
	const fitted = fitFrames(copied, nodes, layout, column, similarity);
	const bounds = measureBounds(fitted.values());
	const keepsLeft = sameBreakpoint && similarity.sameWidth;
	const left = keepsLeft ? bounds.x : keepInside(bounds.x, bounds.width, layout.width);
	const top = placeTop(document, container, layout, bounds, similarity);
	return avoidCovering(
		moveFrames(fitted, { x: left - bounds.x, y: top - bounds.y }),
		listFrames(document, container, layout).map(({ frame }) => frame)
	);
}

function rankByLayer(
	{ roots, nodes }: ClipboardContent,
	arrangement: Arrangement
): ReadonlyMap<NodeId, number> {
	const readLayer = (id: NodeId) =>
		nodes[id].type === 'connector' ? resolveConnectorLayer(nodes[id]) : arrangement.frames[id].z;
	const sorted = [...roots].sort((a, b) => readLayer(a) - readLayer(b));
	return new Map(sorted.map((id, rank) => [id, rank]));
}

export function placePasted(
	document: ArticleDocument,
	containerId: NodeId,
	content: ClipboardContent
): PastedPlacement {
	const container = findContainer(document, buildDocumentTree(document), containerId);
	const frames = new Map<NodeId, Frames>();
	const connectorLayers = new Map<NodeId, number>();
	if (!container) return { frames, connectorLayers };
	for (const layout of listOwnLayouts(container.node)) {
		const source = SIMILAR_BREAKPOINTS[layout.source].find(
			(breakpoint) => content.arrangements[breakpoint]
		);
		const arrangement = source && content.arrangements[source];
		if (!arrangement) continue;
		const ranks = rankByLayer(content, arrangement);
		const base = findNextZ(document, container, layout);
		const readLayer = (id: NodeId) => Math.min(base + (ranks.get(id) ?? 0), MAX_FRAME_Z);
		const placed = placeInLayout(
			document,
			container,
			layout,
			content,
			arrangement,
			source === layout.source
		);
		for (const [id, frame] of placed) {
			const layered = canonicalizeFrame({ ...frame, z: readLayer(id) });
			frames.set(id, { ...frames.get(id), [layout.source]: layered });
		}
		for (const id of content.roots.filter((root) => content.nodes[root].type === 'connector')) {
			connectorLayers.set(id, Math.max(connectorLayers.get(id) ?? base, readLayer(id)));
		}
	}
	return { frames, connectorLayers };
}
