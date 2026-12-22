// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { layoutConnectors } from '#lib/features/documents/connectors.ts';
import {
	BREAKPOINTS,
	canonicalizeFrame,
	mapLayoutContainers,
	readLayouts,
	resolveFrame,
	resolveLayout,
	type ResolvedLayout
} from '#lib/features/documents/layout.ts';
import { STYLE_GROUPS } from '#lib/features/documents/node-style.ts';
import {
	applyTransaction,
	insertNode,
	moveNode,
	setFrame,
	setNodeField,
	type Operation
} from '#lib/features/documents/operations.ts';
import { resolvePath } from '#lib/features/documents/paths.ts';
import { buildDocumentTree, type DocumentTree } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	AutoAlign,
	AutoDirection,
	AutoLayout,
	Breakpoint,
	DocumentNode,
	Frame,
	Frames,
	GroupNode,
	Layout,
	Layouts,
	NodeId
} from '#lib/features/documents/types.ts';
import { boundingRect, boxCenter, rotatePoint, unionRects, type Rect } from './geometry.ts';
import { deleteNodes, isConnector, listInnerConnectors } from '../connectors/connections.ts';
import { scalePathToFrame } from '../drawing/path-nodes.ts';
import { listStackingOrder, setConnectorLayer } from './layers.ts';

export type GroupLayoutMode = 'free' | AutoDirection | 'flow';

export interface AutoLayoutSettings {
	gap: number;
	padding: number;
	align: AutoAlign;
}

export const DEFAULT_AUTO_LAYOUT: AutoLayoutSettings = { gap: 16, padding: 0, align: 'start' };

const GROUP_FIELDS: ReadonlySet<string> = new Set([
	'type',
	'children',
	'layouts',
	'frames',
	'style',
	'name',
	'locked'
]);
const GROUP_STYLES: ReadonlySet<string> = new Set(STYLE_GROUPS.group);
const UNGROUPABLE_TYPES: ReadonlySet<string> = new Set([
	'article',
	'profile',
	'section',
	'heading'
]);
export const MAX_GROUP_WIDTH = 4000;
export const MAX_GROUP_HEIGHT = 100_000;
const FALLBACK_GROUP_SIZE = { width: 400, height: 240 };
const TRANSPARENT_FILL = '#00000000';

interface Structure {
	document: ArticleDocument;
	tree: DocumentTree;
	containers: ReadonlyMap<NodeId, NodeId>;
	parents: ReadonlyMap<NodeId, NodeId>;
}

function readStructure(document: ArticleDocument): Structure {
	const tree = buildDocumentTree(document);
	const parents = new Map<NodeId, NodeId>();
	for (const [parent, children] of tree.children) {
		for (const child of children) parents.set(child, parent);
	}
	return { document, tree, containers: mapLayoutContainers(document, tree), parents };
}

function listOwnFreeLayouts(structure: Structure, containerId: NodeId): ResolvedLayout[] {
	const container = structure.document.nodes[containerId];
	return BREAKPOINTS.flatMap((breakpoint) => {
		const layout = resolveLayout(container, breakpoint);
		return layout?.source === breakpoint ? [layout] : [];
	});
}

function isPlacedFreely(structure: Structure, id: NodeId): boolean {
	const containerId = structure.containers.get(id);
	return containerId !== undefined && listOwnFreeLayouts(structure, containerId).length > 0;
}

function readFrames(structure: Structure, id: NodeId): Frames | undefined {
	return structure.document.nodes[id]?.frames as Frames | undefined;
}

function listMembers(structure: Structure, containerId: NodeId): Set<NodeId> {
	return new Set(
		[...structure.containers].filter(([, container]) => container === containerId).map(([id]) => id)
	);
}

function frameBounds(frame: Frame): Rect {
	return boundingRect({ ...frame, rotation: frame.rotation ?? 0 });
}

function clampSize(value: number, max: number): number {
	return Math.min(Math.max(Math.round(value), 1), max);
}

function hasOnlyGroupFields(node: GroupNode): boolean {
	return Object.keys(node).every((field) => GROUP_FIELDS.has(field));
}

function hasUnknownStyles({ style }: GroupNode): boolean {
	return Object.keys(style ?? {}).some((group) => !GROUP_STYLES.has(group));
}

function hasUnknownLayouts(node: GroupNode): boolean {
	const layouts = readLayouts(node);
	if (!layouts) return false;
	return Object.entries(layouts).some(
		([key, layout]) =>
			!BREAKPOINTS.includes(key as Breakpoint) ||
			(layout as Layout | undefined)?.mode === undefined ||
			!['free', 'auto'].includes((layout as Layout).mode)
	);
}

function sortByTreeOrder(structure: Structure, ids: readonly NodeId[]): NodeId[] {
	const order = structure.tree.order;
	return [...ids].sort((a, b) => order.indexOf(a) - order.indexOf(b));
}

function listGroupable(document: ArticleDocument, ids: readonly NodeId[]): NodeId[] {
	return ids.filter((id) => !isConnector(document.nodes[id]));
}

export function describeGroupBlocker(
	document: ArticleDocument,
	selection: readonly NodeId[]
): string | undefined {
	const ids = listGroupable(document, selection);
	if (ids.length === 0) return m.studio_blocker_select_elements_to_group();
	const structure = readStructure(document);
	if (ids.some((id) => UNGROUPABLE_TYPES.has(document.nodes[id]?.type ?? 'article'))) {
		return m.studio_blocker_ungroupable_types();
	}
	const parent = structure.parents.get(ids[0]);
	if (parent === undefined || ids.some((id) => structure.parents.get(id) !== parent)) {
		return m.studio_blocker_same_parent();
	}
	const containerId = structure.containers.get(ids[0]);
	if (containerId === undefined) return m.studio_blocker_same_parent();
	const layouts = listOwnFreeLayouts(structure, containerId);
	const freeBreakpoints = new Set<string>(layouts.map((layout) => layout.source));
	for (const id of ids) {
		const frames = readFrames(structure, id) ?? {};
		if (Object.keys(frames).some((key) => !freeBreakpoints.has(key))) {
			return m.studio_blocker_unsupported_layout();
		}
		if (layouts.some((layout) => !resolveFrame(frames, layout))) {
			return m.studio_blocker_missing_frames();
		}
	}
	return undefined;
}

export function groupNodes(
	document: ArticleDocument,
	ids: readonly NodeId[],
	groupId: NodeId
): Operation[] {
	const structure = readStructure(document);
	const ordered = sortByTreeOrder(structure, listGroupable(document, ids));
	const connectors = listInnerConnectors(document, structure.tree, ordered);
	const geometries = layoutConnectors(document, structure.tree);
	const members = new Set([...ordered, ...connectors]);
	const parentId = structure.parents.get(ordered[0]);
	const containerId = structure.containers.get(ordered[0]);
	if (parentId === undefined || containerId === undefined) return [];
	const siblings = structure.tree.children.get(parentId) ?? [];
	const group: GroupNode = { type: 'group', children: [] };
	const layouts: Layouts = {};
	const frames: Frames = {};
	const childLayers: Operation[] = [];
	for (const layout of listOwnFreeLayouts(structure, containerId)) {
		const placed = ordered.flatMap((id) => {
			const frame = resolveFrame(readFrames(structure, id), layout);
			return frame ? [{ id, frame }] : [];
		});
		const drawn = connectors.flatMap((id) => geometries.get(id)?.[layout.source]?.bounds ?? []);
		const bounds = unionRects([...placed.map(({ frame }) => frameBounds(frame)), ...drawn]);
		if (!bounds) continue;
		const x = Math.floor(bounds.x);
		const y = Math.floor(bounds.y);
		const width = clampSize(Math.ceil(bounds.x + bounds.width) - x, MAX_GROUP_WIDTH);
		const height = clampSize(Math.ceil(bounds.y + bounds.height) - y, MAX_GROUP_HEIGHT);
		const z = Math.max(...placed.map(({ frame }) => Math.round(frame.z)));
		frames[layout.source] = { x, y, width, height, z };
		layouts[layout.source] = { mode: 'free', width, height };
		const frameById = new Map(placed.map(({ id, frame }) => [id, frame]));
		listStackingOrder(document, structure.tree, layout, members).forEach((id, rank) => {
			const frame = frameById.get(id);
			childLayers.push(
				frame
					? setFrame(
							id,
							layout.source,
							canonicalizeFrame({ ...frame, x: frame.x - x, y: frame.y - y, z: rank })
						)
					: setConnectorLayer(id, rank)
			);
		});
	}
	if (Object.keys(layouts).length > 0) group.layouts = layouts;
	if (Object.keys(frames).length > 0) group.frames = frames;
	return [
		insertNode(parentId, siblings.indexOf(ordered[0]), groupId, group),
		...sortByTreeOrder(structure, [...members]).map((id, index) => moveNode(id, groupId, index)),
		...childLayers
	];
}

export function describeUngroupBlocker(
	document: ArticleDocument,
	ids: readonly NodeId[]
): string | undefined {
	const groups = ids.filter((id) => document.nodes[id]?.type === 'group');
	if (groups.length === 0) return m.studio_blocker_select_group_to_ungroup();
	const structure = readStructure(document);
	for (const id of groups) {
		const group = document.nodes[id] as GroupNode;
		if (!hasOnlyGroupFields(group) || hasUnknownStyles(group) || hasUnknownLayouts(group)) {
			return m.studio_blocker_group_unpreservable();
		}
		if (createBackdrop(group) && !isPlacedFreely(structure, id)) {
			return m.studio_blocker_group_design_in_flow();
		}
	}
	return undefined;
}

function keepDrawingSize(node: DocumentNode, slot: Frame): Frame {
	const path = node.type === 'path' ? resolvePath(node) : undefined;
	if (!path) return slot;
	const width = Math.min(path.width, slot.width);
	return { ...slot, width, height: (path.height * width) / path.width };
}

function releaseFrame(
	child: DocumentNode,
	childFrame: Frame | undefined,
	groupFrame: Frame,
	groupLayout: ResolvedLayout | undefined,
	index: number,
	count: number
): Frame {
	if (!childFrame || !groupLayout) {
		const height = groupFrame.height / count;
		return keepDrawingSize(child, {
			x: groupFrame.x,
			y: groupFrame.y + index * height,
			width: groupFrame.width,
			height,
			z: 0
		});
	}
	const scale = groupFrame.width / groupLayout.width;
	const groupRotation = groupFrame.rotation ?? 0;
	const groupCenter = { x: groupFrame.width / 2, y: groupFrame.height / 2 };
	const center = boxCenter({
		x: childFrame.x * scale,
		y: childFrame.y * scale,
		width: childFrame.width * scale,
		height: childFrame.height * scale
	});
	const rotated = rotatePoint(
		{ x: center.x - groupCenter.x, y: center.y - groupCenter.y },
		groupRotation
	);
	const width = childFrame.width * scale;
	const height = childFrame.height * scale;
	return {
		...childFrame,
		x: groupFrame.x + groupCenter.x + rotated.x - width / 2,
		y: groupFrame.y + groupCenter.y + rotated.y - height / 2,
		width,
		height,
		rotation: (childFrame.rotation ?? 0) + groupRotation
	};
}

function createBackdrop({ style }: GroupNode): DocumentNode | undefined {
	if (!style || Object.keys(style).length === 0) return undefined;
	const { background, ...box } = style;
	const { color, ...paint } = background ?? {};
	const backdropStyle = Object.keys(paint).length > 0 ? { ...box, background: paint } : box;
	return {
		type: 'shape',
		shape: 'rectangle',
		fill: color ?? TRANSPARENT_FILL,
		...(Object.keys(backdropStyle).length > 0 ? { style: backdropStyle } : {})
	};
}

function ungroupNode(
	document: ArticleDocument,
	groupId: NodeId,
	createId: () => NodeId
): Operation[] {
	const structure = readStructure(document);
	const group = document.nodes[groupId] as GroupNode;
	const parentId = structure.parents.get(groupId);
	const containerId = structure.containers.get(groupId);
	if (parentId === undefined || containerId === undefined) return [];
	const children = structure.tree.children.get(groupId) ?? [];
	const elements = listGroupable(document, children);
	const index = (structure.tree.children.get(parentId) ?? []).indexOf(groupId);
	const layouts = listOwnFreeLayouts(structure, containerId);
	const backdrop = layouts.length > 0 ? createBackdrop(group) : undefined;
	const backdropId = backdrop ? createId() : undefined;
	const backdropFrames: Frames = {};
	const frameOperations: Operation[] = [];
	const released = new Set(layouts.map((layout) => layout.source));
	for (const child of children) {
		for (const key of Object.keys(readFrames(structure, child) ?? {})) {
			if (!released.has(key as Breakpoint)) {
				frameOperations.push(setFrame(child, key as Breakpoint, undefined));
			}
		}
	}
	const members = listMembers(structure, containerId);
	for (const layout of layouts) {
		const groupFrame = resolveFrame(group.frames, layout);
		if (!groupFrame) continue;
		const groupLayout = resolveLayout(group, layout.source);
		const inner = groupLayout
			? listStackingOrder(document, structure.tree, groupLayout, new Set(children))
			: [];
		const childOrder = [...inner, ...children.filter((child) => !inner.includes(child))];
		const order = listStackingOrder(document, structure.tree, layout, members).flatMap((id) =>
			id === groupId ? [...(backdropId ? [backdropId] : []), ...childOrder] : [id]
		);
		order.forEach((id, z) => {
			if (id === backdropId) {
				backdropFrames[layout.source] = canonicalizeFrame({ ...groupFrame, z });
				return;
			}
			if (isConnector(document.nodes[id])) {
				frameOperations.push(setConnectorLayer(id, z));
				return;
			}
			const placed = childOrder.includes(id);
			const frame = placed
				? releaseFrame(
						document.nodes[id],
						groupLayout && resolveFrame(readFrames(structure, id), groupLayout),
						groupFrame,
						groupLayout,
						elements.indexOf(id),
						elements.length
					)
				: resolveFrame(readFrames(structure, id), layout);
			if (!frame || (!placed && frame.z === z)) return;
			frameOperations.push(setFrame(id, layout.source, canonicalizeFrame({ ...frame, z })));
		});
	}
	const inserted =
		backdrop && backdropId
			? [insertNode(parentId, index, backdropId, { ...backdrop, frames: backdropFrames })]
			: [];
	const start = index + inserted.length;
	const moves = children.map((child, offset) => moveNode(child, parentId, start + offset));
	const { document: emptied } = applyTransaction(document, {
		label: m.studio_command_ungroup(),
		operations: [...inserted, ...moves]
	});
	return [...inserted, ...moves, ...frameOperations, ...deleteNodes(emptied, [groupId])];
}

export function ungroupNodes(
	document: ArticleDocument,
	ids: readonly NodeId[],
	createId: () => NodeId
): Operation[] {
	const operations: Operation[] = [];
	let current = document;
	for (const id of ids) {
		if (current.nodes[id]?.type !== 'group') continue;
		const step = ungroupNode(current, id, createId);
		operations.push(...step);
		current = applyTransaction(current, {
			label: m.studio_command_ungroup(),
			operations: step
		}).document;
	}
	return operations;
}

function readEffectiveLayout(
	group: GroupNode | undefined,
	breakpoint: Breakpoint
): { source: Breakpoint; layout: Layout } | undefined {
	const layouts = readLayouts(group);
	const own = layouts?.[breakpoint];
	if (own) return { source: breakpoint, layout: own };
	const inherited = breakpoint === 'medium' ? layouts?.wide : undefined;
	return inherited && { source: 'wide', layout: inherited };
}

export interface GroupLayoutState {
	mode: GroupLayoutMode | 'unknown';
	inheritedFrom: Breakpoint | undefined;
	auto: AutoLayoutSettings | undefined;
}

export function readGroupLayout(
	group: GroupNode | undefined,
	breakpoint: Breakpoint
): GroupLayoutState {
	const effective = readEffectiveLayout(group, breakpoint);
	const inheritedFrom = effective && effective.source !== breakpoint ? effective.source : undefined;
	const layout = effective?.layout;
	if (!layout) return { mode: 'flow', inheritedFrom, auto: undefined };
	if (layout.mode === 'free') return { mode: 'free', inheritedFrom, auto: undefined };
	if (layout.mode !== 'auto') return { mode: 'unknown', inheritedFrom, auto: undefined };
	const { direction, gap, padding, align } = layout as AutoLayout;
	const mode = direction === 'row' || direction === 'column' ? direction : 'unknown';
	return { mode, inheritedFrom, auto: { gap, padding, align } };
}

export function describeLayoutModeBlocker(
	group: GroupNode | undefined,
	breakpoint: Breakpoint,
	mode: GroupLayoutMode
): string | undefined {
	if (mode === 'flow' && breakpoint === 'medium' && readLayouts(group)?.wide) {
		return m.studio_blocker_medium_uses_wide();
	}
	return undefined;
}

function withLayout(group: GroupNode, breakpoint: Breakpoint, layout: Layout | undefined) {
	const layouts: Layouts = { ...(readLayouts(group) ?? {}) };
	if (layout) layouts[breakpoint] = layout;
	else delete layouts[breakpoint];
	return Object.keys(layouts).length === 0 ? undefined : layouts;
}

export interface FreeLayoutPlacement {
	size: { width: number; height: number } | undefined;
	childBoxes: ReadonlyMap<NodeId, Rect>;
}

export function setGroupLayoutMode(
	document: ArticleDocument,
	groupId: NodeId,
	breakpoint: Breakpoint,
	mode: GroupLayoutMode,
	placement: FreeLayoutPlacement
): Operation[] {
	const group = document.nodes[groupId] as GroupNode | undefined;
	if (group?.type !== 'group') return [];
	const children = listGroupable(document, buildDocumentTree(document).children.get(groupId) ?? []);
	const current = readEffectiveLayout(group, breakpoint)?.layout;
	if (mode === 'free') {
		const size = placement.size ?? FALLBACK_GROUP_SIZE;
		const width = clampSize(size.width, MAX_GROUP_WIDTH);
		const height = clampSize(size.height, MAX_GROUP_HEIGHT);
		const count = Math.max(children.length, 1);
		return [
			setNodeField(
				groupId,
				'layouts',
				withLayout(group, breakpoint, { mode: 'free', width, height })
			),
			...children.map((child, index) => {
				const box = placement.childBoxes.get(child) ?? {
					x: 0,
					y: (index * height) / count,
					width,
					height: height / count
				};
				return setFrame(child, breakpoint, canonicalizeFrame({ ...box, z: index }));
			})
		];
	}
	const clearFrames = children.flatMap((child) => {
		const node = document.nodes[child];
		const frame = (node.frames as Frames | undefined)?.[breakpoint];
		if (!frame) return [];
		return [...scalePathToFrame(child, node, frame), setFrame(child, breakpoint, undefined)];
	});
	if (mode === 'flow') {
		return [
			setNodeField(groupId, 'layouts', withLayout(group, breakpoint, undefined)),
			...clearFrames
		];
	}
	const settings = current?.mode === 'auto' ? (current as AutoLayout) : { ...DEFAULT_AUTO_LAYOUT };
	const layout: AutoLayout = {
		...(current?.mode === 'auto' ? current : {}),
		mode: 'auto',
		direction: mode,
		gap: settings.gap,
		padding: settings.padding,
		align: settings.align
	};
	return [setNodeField(groupId, 'layouts', withLayout(group, breakpoint, layout)), ...clearFrames];
}

export function updateAutoLayout(
	document: ArticleDocument,
	groupId: NodeId,
	breakpoint: Breakpoint,
	settings: Partial<AutoLayoutSettings>
): Operation[] {
	const group = document.nodes[groupId] as GroupNode | undefined;
	const current = readEffectiveLayout(group, breakpoint)?.layout;
	if (group?.type !== 'group' || current?.mode !== 'auto') return [];
	return [
		setNodeField(groupId, 'layouts', withLayout(group, breakpoint, { ...current, ...settings }))
	];
}

export function frameOperations(
	document: ArticleDocument,
	id: NodeId,
	breakpoint: Breakpoint,
	frame: Frame
): Operation[] {
	const operations: Operation[] = [setFrame(id, breakpoint, frame)];
	const node = document.nodes[id];
	if (node?.type !== 'group') return operations;
	const group = node as GroupNode;
	const layout = readLayouts(group)?.[breakpoint];
	const previous = group.frames?.[breakpoint];
	if (layout?.mode !== 'free' || !previous) return operations;
	if (layout.width !== previous.width || layout.height !== previous.height) return operations;
	const width = clampSize(frame.width, MAX_GROUP_WIDTH);
	const height = clampSize(frame.height, MAX_GROUP_HEIGHT);
	if (layout.width === width && layout.height === height) return operations;
	operations.push(
		setNodeField(id, 'layouts', withLayout(group, breakpoint, { ...layout, width, height }))
	);
	return operations;
}

export function groupNodesWithAutoLayout(
	document: ArticleDocument,
	ids: readonly NodeId[],
	groupId: NodeId,
	direction: AutoDirection
): Operation[] {
	const grouping = groupNodes(document, ids, groupId);
	const grouped = applyTransaction(document, {
		label: m.studio_history_group(),
		operations: grouping
	}).document;
	const group = grouped.nodes[groupId] as GroupNode | undefined;
	const breakpoints = Object.keys(readLayouts(group) ?? {}) as Breakpoint[];
	let current = grouped;
	const layoutOperations = breakpoints.flatMap((breakpoint) => {
		const step = setGroupLayoutMode(current, groupId, breakpoint, direction, {
			size: undefined,
			childBoxes: new Map()
		});
		current = applyTransaction(current, {
			label: m.studio_more_tool_auto_layout(),
			operations: step
		}).document;
		return step;
	});
	return [...grouping, ...layoutOperations];
}
