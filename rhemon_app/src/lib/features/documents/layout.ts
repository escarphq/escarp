// SPDX-License-Identifier: AGPL-3.0-only

import { MAX_COLUMN_GRID_COUNT, MIN_COLUMN_GRID_COUNT } from './limits.ts';
import type { DocumentTree } from './tree.ts';
import type {
	ArticleDocument,
	AutoAlign,
	AutoDirection,
	Breakpoint,
	ColumnGrid,
	DocumentNode,
	Frame,
	Frames,
	FreeLayout,
	KnownNodeType,
	Layouts,
	NodeId
} from './types.ts';

export const BREAKPOINTS: readonly Breakpoint[] = ['compact', 'medium', 'wide'];

export const AUTO_LAYOUT_SPACING_MAX = 1000;

const LAYOUT_CONTAINER_TYPES: ReadonlySet<string> = new Set<KnownNodeType>([
	'article',
	'profile',
	'group'
]);

const AUTO_LAYOUT_CONTAINER_TYPES: ReadonlySet<string> = new Set<KnownNodeType>(['group']);

const AUTO_DIRECTIONS: ReadonlySet<unknown> = new Set<AutoDirection>(['row', 'column']);

const AUTO_ALIGNS: ReadonlySet<unknown> = new Set<AutoAlign>(['start', 'center', 'end', 'stretch']);

const LAYOUT_SOURCES: Readonly<Record<Breakpoint, readonly Breakpoint[]>> = {
	compact: ['compact'],
	medium: ['medium', 'wide'],
	wide: ['wide']
};

export interface ResolvedLayout {
	source: Breakpoint;
	width: number;
	height: number;
	paddingBottom: number;
}

export type ResolvedLayouts = Partial<Record<Breakpoint, ResolvedLayout>>;

export interface ResolvedAutoLayout {
	source: Breakpoint;
	direction: AutoDirection;
	gap: number;
	padding: number;
	align: AutoAlign;
}

export type ResolvedAutoLayouts = Partial<Record<Breakpoint, ResolvedAutoLayout>>;

export interface ResolvedColumnGrid {
	count: number;
	gutter: number;
	margin: number;
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null;
}

function isFiniteNumber(value: unknown): value is number {
	return typeof value === 'number' && Number.isFinite(value);
}

function isFreeLayout(layout: Record<string, unknown>): layout is FreeLayout {
	const { mode, width, height } = layout;
	return (
		mode === 'free' && isFiniteNumber(width) && isFiniteNumber(height) && width > 0 && height > 0
	);
}

function isSpacing(value: unknown): value is number {
	return isFiniteNumber(value) && value >= 0 && value <= AUTO_LAYOUT_SPACING_MAX;
}

function readAutoLayout(
	layout: Record<string, unknown>,
	source: Breakpoint
): ResolvedAutoLayout | undefined {
	const { mode, direction, gap, padding, align } = layout;
	if (mode !== 'auto' || !AUTO_DIRECTIONS.has(direction) || !AUTO_ALIGNS.has(align)) {
		return undefined;
	}
	if (!isSpacing(gap) || !isSpacing(padding)) return undefined;
	return {
		source,
		direction: direction as AutoDirection,
		gap,
		padding,
		align: align as AutoAlign
	};
}

function isFrame(frame: unknown): frame is Frame {
	if (!isRecord(frame)) return false;
	const { x, y, width, height, rotation, z } = frame;
	return (
		[x, y, width, height, z].every(isFiniteNumber) &&
		(rotation === undefined || isFiniteNumber(rotation))
	);
}

export function readLayouts(container: DocumentNode | undefined): Layouts | undefined {
	if (!container || !LAYOUT_CONTAINER_TYPES.has(container.type)) return undefined;
	const layouts: unknown = container.layouts;
	return isRecord(layouts) ? layouts : undefined;
}

function findOwnLayout(
	container: DocumentNode | undefined,
	breakpoint: Breakpoint
): { source: Breakpoint; layout: Record<string, unknown> } | undefined {
	const layouts = readLayouts(container);
	for (const source of LAYOUT_SOURCES[breakpoint]) {
		const layout: unknown = layouts?.[source];
		if (isRecord(layout)) return { source, layout };
	}
	return undefined;
}

export function resolveLayout(
	container: DocumentNode | undefined,
	breakpoint: Breakpoint
): ResolvedLayout | undefined {
	const own = findOwnLayout(container, breakpoint);
	if (!own || !isFreeLayout(own.layout)) return undefined;
	const { width, height, paddingBottom } = own.layout;
	return {
		source: own.source,
		width,
		height,
		paddingBottom: container?.type !== 'group' && isSpacing(paddingBottom) ? paddingBottom : 0
	};
}

function readColumnGrid(grid: unknown): ResolvedColumnGrid | undefined {
	if (!isRecord(grid)) return undefined;
	const { count, gutter = 0, margin = 0 } = grid;
	if (typeof count !== 'number' || !Number.isInteger(count)) return undefined;
	if (count < MIN_COLUMN_GRID_COUNT || count > MAX_COLUMN_GRID_COUNT) return undefined;
	if (!isSpacing(gutter) || !isSpacing(margin)) return undefined;
	return { count, gutter, margin };
}

export function resolveColumnGrid(
	container: DocumentNode | undefined,
	breakpoint: Breakpoint
): ResolvedColumnGrid | undefined {
	const own = findOwnLayout(container, breakpoint);
	if (!own || !isFreeLayout(own.layout)) return undefined;
	return readColumnGrid(own.layout.columnGrid);
}

export function withColumnGrid(
	container: DocumentNode,
	breakpoint: Breakpoint,
	grid: ResolvedColumnGrid | undefined
): Layouts | undefined {
	const layouts = readLayouts(container);
	const layout: unknown = layouts?.[breakpoint];
	if (!layouts || !isRecord(layout) || !isFreeLayout(layout)) return undefined;
	const next: FreeLayout = { ...layout };
	if (grid) {
		const current: unknown = layout.columnGrid;
		const written: ColumnGrid = { ...(isRecord(current) ? current : {}), count: grid.count };
		if (grid.gutter > 0) written.gutter = grid.gutter;
		else delete written.gutter;
		if (grid.margin > 0) written.margin = grid.margin;
		else delete written.margin;
		next.columnGrid = written;
	} else {
		delete next.columnGrid;
	}
	return { ...layouts, [breakpoint]: next };
}

export function resolveAutoLayout(
	container: DocumentNode | undefined,
	breakpoint: Breakpoint
): ResolvedAutoLayout | undefined {
	if (!container || !AUTO_LAYOUT_CONTAINER_TYPES.has(container.type)) return undefined;
	const own = findOwnLayout(container, breakpoint);
	return own && readAutoLayout(own.layout, own.source);
}

export function resolveLayouts(container: DocumentNode | undefined): ResolvedLayouts {
	const resolved: ResolvedLayouts = {};
	for (const breakpoint of BREAKPOINTS) {
		const layout = resolveLayout(container, breakpoint);
		if (layout) resolved[breakpoint] = layout;
	}
	return resolved;
}

export function resolveAutoLayouts(container: DocumentNode | undefined): ResolvedAutoLayouts {
	const resolved: ResolvedAutoLayouts = {};
	for (const breakpoint of BREAKPOINTS) {
		const layout = resolveAutoLayout(container, breakpoint);
		if (layout) resolved[breakpoint] = layout;
	}
	return resolved;
}

export function hasFreeLayout(container: DocumentNode | undefined): boolean {
	return Object.keys(resolveLayouts(container)).length > 0;
}

export function isLayoutContainer(node: DocumentNode | undefined): boolean {
	return node !== undefined && LAYOUT_CONTAINER_TYPES.has(node.type);
}

export function mapLayoutContainers(
	document: ArticleDocument,
	tree: DocumentTree
): Map<NodeId, NodeId> {
	const containers = new Map<NodeId, NodeId>();
	if (tree.root === undefined) return containers;
	const pending: [NodeId, NodeId][] = [];
	const visitChildren = (parent: NodeId, container: NodeId) => {
		for (const child of tree.children.get(parent) ?? []) pending.push([child, container]);
	};
	visitChildren(tree.root, tree.root);
	for (let next = pending.pop(); next; next = pending.pop()) {
		const [id, container] = next;
		containers.set(id, container);
		visitChildren(id, isLayoutContainer(document.nodes[id]) ? id : container);
	}
	return containers;
}

export function hasDesignedLayout(document: ArticleDocument, tree: DocumentTree): boolean {
	return tree.order.some((id) => {
		const node = document.nodes[id];
		return (
			isLayoutContainer(node) &&
			(hasFreeLayout(node) || Object.keys(resolveAutoLayouts(node)).length > 0)
		);
	});
}

export function resolveFrame(
	frames: Frames | undefined,
	layout: ResolvedLayout
): Frame | undefined {
	const frame: unknown = frames?.[layout.source];
	return isFrame(frame) ? frame : undefined;
}

export function canonicalizeFrame(frame: Frame): Frame {
	const rotation = Math.round(frame.rotation ?? 0);
	const canonical: Frame = {
		...frame,
		x: Math.round(frame.x),
		y: Math.round(frame.y),
		width: Math.round(frame.width),
		height: Math.round(frame.height),
		z: Math.round(frame.z)
	};
	if (rotation === 0) delete canonical.rotation;
	else canonical.rotation = rotation;
	return canonical;
}
