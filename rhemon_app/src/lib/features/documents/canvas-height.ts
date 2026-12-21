// SPDX-License-Identifier: AGPL-3.0-only

import { BREAKPOINTS, isLayoutContainer, resolveFrame, resolveLayout } from './layout.ts';
import type { ResolvedLayout } from './layout.ts';
import { resolveStroke } from './paths.ts';
import { buildDocumentTree, isPlaceable, type DocumentTree } from './tree.ts';
import type { ArticleDocument, Breakpoint, DocumentNode, Frame, Frames, NodeId } from './types.ts';

export const MAX_ARTICLE_CANVAS_HEIGHT = 50_000;
export const MAX_PROFILE_CANVAS_HEIGHT = 20_000;

const ROUNDING_TOLERANCE = 0.001;
const MAX_VISIBLE_STROKE_REACH = 48;
const DEGREES_PER_RADIAN = 180 / Math.PI;

const WIDEST_CONTAINERS: Readonly<Record<Breakpoint, number>> = {
	compact: 640,
	medium: 1024,
	wide: 1280
};

export interface ElementExtent {
	id: NodeId;
	frame: Frame;
	bottom: number;
	spansCanvas: boolean;
	excess: number;
}

export interface MeasuredCanvas {
	container: NodeId;
	breakpoint: Breakpoint;
	layout: ResolvedLayout;
	height: number;
	renderedHeight: number;
	extents: readonly ElementExtent[];
}

export interface Member {
	id: NodeId;
	node: DocumentNode;
	frame: Frame;
}

export interface Placement {
	x: number;
	y: number;
	scale: number;
	rotation: number;
}

export interface Measurement {
	document: ArticleDocument;
	tree: DocumentTree;
	breakpoint: Breakpoint;
	boxHeights: Map<NodeId, number>;
}

interface Surroundings {
	container: ResolvedLayout | undefined;
	width: number;
	unit: number;
}

const measuredDocuments = new WeakMap<ArticleDocument, readonly MeasuredCanvas[]>();

export const CANVAS_PLACEMENT: Placement = { x: 0, y: 0, scale: 1, rotation: 0 };

function locate(placement: Placement, x: number, y: number): { x: number; y: number } {
	const cos = Math.cos(placement.rotation);
	const sin = Math.sin(placement.rotation);
	return {
		x: placement.x + placement.scale * (x * cos - y * sin),
		y: placement.y + placement.scale * (x * sin + y * cos)
	};
}

function measureStrokeReach(node: DocumentNode): number {
	const width = node.type === 'path' ? resolveStroke(node.stroke)?.width : undefined;
	return Math.min((width ?? 0) / 2, MAX_VISIBLE_STROKE_REACH);
}

function measureVerticalReach(
	node: DocumentNode,
	width: number,
	height: number,
	rotation: number
): number {
	const stroke = measureStrokeReach(node);
	const horizontal = (width / 2 + stroke) * Math.abs(Math.sin(rotation));
	const vertical = (height / 2 + stroke) * Math.abs(Math.cos(rotation));
	return node.type === 'shape' && node.shape === 'ellipse'
		? Math.hypot(horizontal, vertical)
		: horizontal + vertical;
}

function listMembers(
	{ document, tree }: Measurement,
	container: NodeId,
	layout: ResolvedLayout
): Member[] {
	const members: Member[] = [];
	const collect = (parent: NodeId) => {
		for (const id of tree.children.get(parent) ?? []) {
			const node = document.nodes[id];
			const frame = isPlaceable(node) ? resolveFrame(node.frames, layout) : undefined;
			if (frame) members.push({ id, node, frame });
			if (!isLayoutContainer(node)) collect(id);
		}
	};
	collect(container);
	return members;
}

export function placeCenter(container: Placement, frame: Frame, height: number): Placement {
	return {
		...locate(container, frame.x + frame.width / 2, frame.y + height / 2),
		scale: container.scale,
		rotation: container.rotation + (frame.rotation ?? 0) / DEGREES_PER_RADIAN
	};
}

export function placeContent(
	center: Placement,
	frame: Frame,
	height: number,
	layout: ResolvedLayout
): Placement {
	return {
		...locate(center, -frame.width / 2, -height / 2),
		scale: (center.scale * frame.width) / layout.width,
		rotation: center.rotation
	};
}

export function startMeasurement(
	document: ArticleDocument,
	tree: DocumentTree,
	breakpoint: Breakpoint
): Measurement {
	return { document, tree, breakpoint, boxHeights: new Map() };
}

export function measureBoxHeight(measurement: Measurement, { id, node, frame }: Member): number {
	const known = measurement.boxHeights.get(id);
	if (known !== undefined) return known;
	const layout = resolveLayout(node, measurement.breakpoint);
	if (!layout) return frame.height;
	const content = listMembers(measurement, id, layout).reduce(
		(lowest, child) => Math.max(lowest, child.frame.y + measureBoxHeight(measurement, child)),
		layout.height
	);
	const height = Math.max(frame.height, (content * frame.width) / layout.width);
	measurement.boxHeights.set(id, height);
	return height;
}

function measureBottom(measurement: Measurement, member: Member, container: Placement): number {
	const { id, node, frame } = member;
	const height = measureBoxHeight(measurement, member);
	const center = placeCenter(container, frame, height);
	const bottom =
		center.y + container.scale * measureVerticalReach(node, frame.width, height, center.rotation);
	const layout = resolveLayout(node, measurement.breakpoint);
	if (!layout) return bottom;
	const content = placeContent(center, frame, height, layout);
	return listMembers(measurement, id, layout).reduce(
		(lowest, child) => Math.max(lowest, measureBottom(measurement, child, content)),
		bottom
	);
}

function spansCanvas(frame: Frame, layout: ResolvedLayout): boolean {
	return !frame.rotation && frame.x <= 0 && frame.x + frame.width >= layout.width;
}

function measureExcess(measurement: Measurement, member: Member): number {
	const { node, frame } = member;
	if (!frame.rotation) return 0;
	const height = measureBoxHeight(measurement, member);
	const rotation = frame.rotation / DEGREES_PER_RADIAN;
	return height / 2 - measureVerticalReach(node, frame.width, height, rotation);
}

function listElementExtents(
	measurement: Measurement,
	container: NodeId,
	layout: ResolvedLayout
): ElementExtent[] {
	return listMembers(measurement, container, layout).map((member) => ({
		id: member.id,
		frame: member.frame,
		bottom: measureBottom(measurement, member, CANVAS_PLACEMENT),
		spansCanvas: spansCanvas(member.frame, layout),
		excess: measureExcess(measurement, member)
	}));
}

function measureCanvasHeight(layout: ResolvedLayout, extents: readonly ElementExtent[]): number {
	return extents.reduce((height, extent) => {
		const padding = extent.spansCanvas ? 0 : layout.paddingBottom;
		return Math.max(height, Math.ceil(extent.bottom + padding - ROUNDING_TOLERANCE));
	}, layout.height);
}

function measureWidth(
	isRoot: boolean,
	layout: ResolvedLayout | undefined,
	frame: Frame | undefined,
	surroundings: Surroundings
): number {
	if (isRoot && layout) return layout.width;
	return frame ? frame.width * surroundings.unit : surroundings.width;
}

function measureBreakpoint(
	document: ArticleDocument,
	tree: DocumentTree,
	breakpoint: Breakpoint
): MeasuredCanvas[] {
	const measurement = startMeasurement(document, tree, breakpoint);
	const canvases: MeasuredCanvas[] = [];
	const visit = (id: NodeId, surroundings: Surroundings) => {
		const node = document.nodes[id];
		const layout = resolveLayout(node, breakpoint);
		const { container } = surroundings;
		const frame = container && resolveFrame(node.frames as Frames | undefined, container);
		const width = measureWidth(id === tree.root, layout, frame, surroundings);
		if (layout && !frame) {
			const extents = listElementExtents(measurement, id, layout);
			const height = measureCanvasHeight(layout, extents);
			const renderedHeight = Math.round(height * Math.max(1, width / layout.width));
			canvases.push({ container: id, breakpoint, layout, height, renderedHeight, extents });
		}
		const inner = isLayoutContainer(node)
			? { container: layout, width, unit: layout ? width / layout.width : 1 }
			: surroundings;
		for (const child of tree.children.get(id) ?? []) visit(child, inner);
	};
	if (tree.root !== undefined) {
		visit(tree.root, { container: undefined, width: WIDEST_CONTAINERS[breakpoint], unit: 1 });
	}
	return canvases;
}

export function measureCanvases(
	document: ArticleDocument,
	knownTree?: DocumentTree
): readonly MeasuredCanvas[] {
	const known = measuredDocuments.get(document);
	if (known) return known;
	const tree = knownTree ?? buildDocumentTree(document);
	const canvases = BREAKPOINTS.flatMap((breakpoint) =>
		measureBreakpoint(document, tree, breakpoint)
	);
	measuredDocuments.set(document, canvases);
	return canvases;
}

export function getMaxCanvasHeight(document: ArticleDocument): number {
	return document.nodes[document.root]?.type === 'profile'
		? MAX_PROFILE_CANVAS_HEIGHT
		: MAX_ARTICLE_CANVAS_HEIGHT;
}

export function listTooTallCanvases(
	document: ArticleDocument,
	tree: DocumentTree
): MeasuredCanvas[] {
	const limit = getMaxCanvasHeight(document);
	return measureCanvases(document, tree).filter(({ renderedHeight }) => renderedHeight > limit);
}
