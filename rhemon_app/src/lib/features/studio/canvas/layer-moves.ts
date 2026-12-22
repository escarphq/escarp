// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import {
	BREAKPOINTS,
	canonicalizeFrame,
	isLayoutContainer,
	mapLayoutContainers,
	readLayouts,
	resolveLayout
} from '#lib/features/documents/layout.ts';
import { MAX_SECTION_DEPTH } from '#lib/features/documents/limits.ts';
import {
	applyOperation,
	moveNode,
	setFrame,
	type Operation
} from '#lib/features/documents/operations.ts';
import { buildDocumentTree, isPlaceable, type DocumentTree } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	Breakpoint,
	Frame,
	Frames,
	Layout,
	NodeId
} from '#lib/features/documents/types.ts';
import { FrameRelocation } from './container-frames.ts';
import { normalizeRotation } from './geometry.ts';
import { mapLayerLocks, type LayerLock } from './locks.ts';
import { findContainer, findNextZ, placeInContainer } from './placement.ts';

export interface ReadingTarget {
	parentId: NodeId;
	index: number;
}

export type LayerMovePlan = { operations: Operation[] } | { blocker: string };

export type SiblingDirection = 'up' | 'down';

const SECTION_PARENTS: ReadonlySet<string> = new Set(['article', 'profile', 'section']);
const CHILD_HOLDERS: ReadonlySet<string> = new Set(['article', 'profile', 'section', 'group']);
const KNOWN_LAYOUT_MODES: ReadonlySet<unknown> = new Set(['free', 'auto']);
const FALLBACK_SIZE = { width: 320, height: 120 };
const MIN_FRAME_SIZE = 1;

class Outline {
	readonly document: ArticleDocument;
	readonly tree: DocumentTree;
	readonly parents = new Map<NodeId, NodeId>();
	readonly containers: ReadonlyMap<NodeId, NodeId>;
	readonly locks: ReadonlyMap<NodeId, LayerLock>;

	constructor(document: ArticleDocument) {
		this.document = document;
		this.tree = buildDocumentTree(document);
		for (const [parentId, childIds] of this.tree.children) {
			for (const childId of childIds) this.parents.set(childId, parentId);
		}
		this.containers = mapLayoutContainers(document, this.tree);
		this.locks = mapLayerLocks(document, this.tree);
	}

	childrenOf(id: NodeId): readonly NodeId[] {
		return this.tree.children.get(id) ?? [];
	}

	typeOf(id: NodeId | undefined): string | undefined {
		return id === undefined || !Object.hasOwn(this.document.nodes, id)
			? undefined
			: this.document.nodes[id].type;
	}

	isLeadingHeading(id: NodeId): boolean {
		const parentId = this.parents.get(id);
		return (
			this.typeOf(id) === 'heading' &&
			parentId !== undefined &&
			SECTION_PARENTS.has(this.typeOf(parentId) ?? '') &&
			this.childrenOf(parentId)[0] === id
		);
	}

	contains(ancestorId: NodeId, id: NodeId): boolean {
		for (let current: NodeId | undefined = id; current; current = this.parents.get(current)) {
			if (current === ancestorId) return true;
		}
		return false;
	}

	sectionDepth(id: NodeId): number {
		let depth = 0;
		for (let current: NodeId | undefined = id; current; current = this.parents.get(current)) {
			if (this.typeOf(current) === 'section') depth += 1;
		}
		return depth;
	}

	sectionHeight(id: NodeId): number {
		const below = Math.max(0, ...this.childrenOf(id).map((child) => this.sectionHeight(child)));
		return below + (this.typeOf(id) === 'section' ? 1 : 0);
	}

	containerFor(parentId: NodeId): NodeId | undefined {
		return isLayoutContainer(this.document.nodes[parentId])
			? parentId
			: this.containers.get(parentId);
	}

	listMoving(ids: readonly NodeId[]): NodeId[] {
		const chosen = new Set(ids.filter((id) => this.parents.has(id)));
		return this.tree.order.filter(
			(id) =>
				chosen.has(id) && ![...chosen].some((other) => other !== id && this.contains(other, id))
		);
	}
}

function hasUnknownLayoutMode(outline: Outline, containerId: NodeId): boolean {
	const layouts = readLayouts(outline.document.nodes[containerId]) ?? {};
	return Object.values(layouts).some(
		(layout) => !KNOWN_LAYOUT_MODES.has((layout as Layout | undefined)?.mode)
	);
}

function describeNodeBlocker(
	outline: Outline,
	id: NodeId,
	target: ReadingTarget
): string | undefined {
	const type = outline.typeOf(id);
	const parentType = outline.typeOf(target.parentId) ?? '';
	if (outline.locks.has(id)) return m.studio_blocker_locked();
	if (type === 'heading') return m.studio_layers_move_heading();
	if (outline.contains(id, target.parentId)) return m.studio_layers_move_into_itself();
	if (type === 'section') {
		if (!SECTION_PARENTS.has(parentType)) return m.studio_layers_move_section_in_group();
		const depth = outline.sectionDepth(target.parentId) + outline.sectionHeight(id);
		if (depth > MAX_SECTION_DEPTH)
			return m.studio_layers_move_too_deep({ depth: MAX_SECTION_DEPTH });
	}
	const from = outline.containers.get(id);
	const to = outline.containerFor(target.parentId);
	if (from === to) return undefined;
	if (!isPlaceable(outline.document.nodes[id]) || from === undefined || to === undefined) {
		return m.studio_layers_move_unsupported();
	}
	if (hasUnknownLayoutMode(outline, from) || hasUnknownLayoutMode(outline, to)) {
		return m.studio_layers_move_unsupported();
	}
	return undefined;
}

function describeTargetBlocker(outline: Outline, target: ReadingTarget): string | undefined {
	const parentType = outline.typeOf(target.parentId);
	if (parentType === undefined || !CHILD_HOLDERS.has(parentType)) {
		return m.studio_layers_move_not_container();
	}
	if (outline.locks.has(target.parentId)) return m.studio_layers_move_locked_container();
	if (SECTION_PARENTS.has(parentType) && target.index < 1) {
		return m.studio_layers_move_before_heading();
	}
	return undefined;
}

function findAnchor(
	outline: Outline,
	target: ReadingTarget,
	moving: ReadonlySet<NodeId>
): NodeId | undefined {
	return outline
		.childrenOf(target.parentId)
		.slice(target.index)
		.find((id) => !moving.has(id));
}

function listChildren(document: ArticleDocument, id: NodeId): readonly NodeId[] {
	const children: unknown = document.nodes[id].children;
	return Array.isArray(children) ? (children as NodeId[]) : [];
}

function planChildMoves(outline: Outline, moving: readonly NodeId[], target: ReadingTarget) {
	const anchor = findAnchor(outline, target, new Set(moving));
	const operations: Operation[] = [];
	let current = outline.document;
	for (const id of moving) {
		const children = listChildren(current, target.parentId);
		const position = anchor === undefined ? children.length : children.indexOf(anchor);
		const currentIndex = children.indexOf(id);
		const index = currentIndex !== -1 && currentIndex < position ? position - 1 : position;
		if (currentIndex === index) continue;
		const operation = moveNode(id, target.parentId, index);
		operations.push(operation);
		current = applyOperation(current, operation).document;
	}
	return operations;
}

function listOwnFreeBreakpoints(outline: Outline, containerId: NodeId): Breakpoint[] {
	const container = outline.document.nodes[containerId];
	return BREAKPOINTS.filter((breakpoint) => {
		const layout = resolveLayout(container, breakpoint);
		return layout?.source === breakpoint;
	});
}

function readAnySize(relocation: FrameRelocation, id: NodeId) {
	for (const breakpoint of BREAKPOINTS) {
		const frame =
			relocation.toDocumentFrame(id, breakpoint) ?? relocation.readFrame(id, breakpoint);
		if (frame) return { width: frame.width, height: frame.height };
	}
	return FALLBACK_SIZE;
}

function fitFrame(frame: Frame, z: number): Frame {
	return canonicalizeFrame({
		...frame,
		width: Math.max(frame.width, MIN_FRAME_SIZE),
		height: Math.max(frame.height, MIN_FRAME_SIZE),
		rotation: normalizeRotation(frame.rotation ?? 0),
		z
	});
}

function planRelocation(outline: Outline, ids: readonly NodeId[], containerId: NodeId) {
	const relocation = new FrameRelocation(outline.document, outline.tree);
	const container = findContainer(outline.document, outline.tree, containerId);
	const destination = outline.document.nodes[containerId];
	const freeBreakpoints = new Set(listOwnFreeBreakpoints(outline, containerId));
	const operations: Operation[] = [];
	for (const breakpoint of BREAKPOINTS) {
		const layout = resolveLayout(destination, breakpoint);
		if (!freeBreakpoints.has(breakpoint) || !layout || !container) {
			for (const id of ids) {
				const frames = outline.document.nodes[id].frames as Frames | undefined;
				if (frames?.[breakpoint]) operations.push(setFrame(id, breakpoint, undefined));
			}
			continue;
		}
		let z = findNextZ(outline.document, container, layout);
		const unplaced = ids.filter((id) => {
			const absolute = relocation.toDocumentFrame(id, breakpoint);
			const local = absolute && relocation.toContainerFrame(absolute, containerId, breakpoint);
			if (!local) return true;
			operations.push(setFrame(id, breakpoint, fitFrame(local, z)));
			z += 1;
			return false;
		});
		const placed = unplaced.map((id) => {
			const size = readAnySize(relocation, id);
			const width = Math.min(size.width, layout.width);
			return { id, measure: () => ({ width, height: size.height }) };
		});
		for (const [id, frame] of placeInContainer(outline.document, container, layout, placed)) {
			operations.push(setFrame(id, breakpoint, fitFrame(frame, z)));
			z += 1;
		}
	}
	return operations;
}

function planFrameChanges(outline: Outline, moving: readonly NodeId[], target: ReadingTarget) {
	const containerId = outline.containerFor(target.parentId);
	if (containerId === undefined) return [];
	const relocated = moving.filter(
		(id) => outline.containers.get(id) !== containerId && isPlaceable(outline.document.nodes[id])
	);
	return relocated.length === 0 ? [] : planRelocation(outline, relocated, containerId);
}

function planMoves(outline: Outline, ids: readonly NodeId[], target: ReadingTarget): LayerMovePlan {
	const moving = outline.listMoving(ids);
	if (moving.length === 0) return { blocker: m.studio_layers_move_nothing() };
	const blocker =
		describeTargetBlocker(outline, target) ??
		moving.map((id) => describeNodeBlocker(outline, id, target)).find(Boolean);
	if (blocker) return { blocker };
	const moves = planChildMoves(outline, moving, target);
	if (moves.length === 0) return { operations: [] };
	return { operations: [...moves, ...planFrameChanges(outline, moving, target)] };
}

export function planReadingMove(
	document: ArticleDocument,
	ids: readonly NodeId[],
	target: ReadingTarget
): LayerMovePlan {
	return planMoves(new Outline(document), ids, target);
}

function findSharedParent(outline: Outline, moving: readonly NodeId[]): NodeId | undefined {
	const parentId = outline.parents.get(moving[0]);
	return moving.every((id) => outline.parents.get(id) === parentId) ? parentId : undefined;
}

function prepareSiblings(
	outline: Outline,
	ids: readonly NodeId[]
): { moving: NodeId[]; parentId: NodeId } | { blocker: string } {
	const moving = outline.listMoving(ids);
	if (moving.length === 0) return { blocker: m.studio_layers_move_nothing() };
	const parentId = findSharedParent(outline, moving);
	if (parentId === undefined) return { blocker: m.studio_layers_move_mixed_parents() };
	return { moving, parentId };
}

export function planSiblingMove(
	document: ArticleDocument,
	ids: readonly NodeId[],
	direction: SiblingDirection
): LayerMovePlan {
	const outline = new Outline(document);
	const prepared = prepareSiblings(outline, ids);
	if ('blocker' in prepared) return prepared;
	const { moving, parentId } = prepared;
	const siblings = outline.childrenOf(parentId);
	const indices = moving.map((id) => siblings.indexOf(id));
	if (direction === 'up') {
		const index = Math.min(...indices) - 1;
		if (index < 0 || outline.isLeadingHeading(siblings[index])) {
			return { blocker: m.studio_layers_move_at_start() };
		}
		return planMoves(outline, moving, { parentId, index });
	}
	const index = Math.max(...indices) + 1;
	if (index >= siblings.length) return { blocker: m.studio_layers_move_at_end() };
	return planMoves(outline, moving, { parentId, index: index + 1 });
}

export function planOutdent(document: ArticleDocument, ids: readonly NodeId[]): LayerMovePlan {
	const outline = new Outline(document);
	const prepared = prepareSiblings(outline, ids);
	if ('blocker' in prepared) return prepared;
	const grandparentId = outline.parents.get(prepared.parentId);
	if (grandparentId === undefined) return { blocker: m.studio_layers_move_outdent_top() };
	const index = outline.childrenOf(grandparentId).indexOf(prepared.parentId) + 1;
	return planMoves(outline, prepared.moving, { parentId: grandparentId, index });
}

export function planIndent(document: ArticleDocument, ids: readonly NodeId[]): LayerMovePlan {
	const outline = new Outline(document);
	const prepared = prepareSiblings(outline, ids);
	if ('blocker' in prepared) return prepared;
	const siblings = outline.childrenOf(prepared.parentId);
	const first = Math.min(...prepared.moving.map((id) => siblings.indexOf(id)));
	const holderId = siblings[first - 1];
	const holderType = outline.typeOf(holderId);
	if (holderId === undefined || (holderType !== 'section' && holderType !== 'group')) {
		return { blocker: m.studio_layers_move_indent_none() };
	}
	const index = outline.childrenOf(holderId).length;
	return planMoves(outline, prepared.moving, { parentId: holderId, index });
}
