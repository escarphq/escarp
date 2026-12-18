// SPDX-License-Identifier: AGPL-3.0-only

import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { canonicalizeFrame } from '#lib/features/documents/layout.ts';
import {
	deleteNode,
	insertNode,
	setFrame,
	setNodeField
} from '#lib/features/documents/operations.ts';
import type { Frame, NodeId, ShapeKind } from '#lib/features/documents/types.ts';
import type { CanvasEditor } from './canvas-editor.svelte.ts';
import { normalizeRotation, type Point } from './geometry.ts';
import {
	placeLayers,
	restackLayers,
	shiftLayers,
	type LayerPlacement,
	type LayerShift
} from './layers.ts';
import { createShape, translateFrames } from './transforms.ts';

export const LAYER_SHIFT_LABELS: Readonly<Record<LayerShift, string>> = {
	forward: 'Bring forward',
	backward: 'Send backward',
	front: 'Bring to front',
	back: 'Send to back'
};

const SHAPE_LABELS: Readonly<Record<ShapeKind, string>> = {
	rectangle: 'Insert rectangle',
	ellipse: 'Insert ellipse'
};

const NUDGE_COALESCE_KEY = 'nudge';

export function listDeletableIds(editor: CanvasEditor): NodeId[] {
	return editor.selectedIds.filter((id) => editor.can(id, 'delete'));
}

export function collectMovableFrames(editor: CanvasEditor): Map<NodeId, Frame> {
	const frames = new Map<NodeId, Frame>();
	for (const id of editor.selectedIds) {
		const frame = editor.frameOf(id);
		if (frame && editor.can(id, 'move')) frames.set(id, frame);
	}
	return frames;
}

export function deleteSelection(editor: CanvasEditor) {
	const ids = listDeletableIds(editor);
	if (ids.length === 0) return;
	editor.store.commit({ label: 'Delete', operations: ids.map((id) => deleteNode(id)) });
	editor.selection.clear();
}

export function nudgeSelection(editor: CanvasEditor, dx: number, dy: number) {
	const frames = collectMovableFrames(editor);
	if (frames.size === 0) return;
	editor.store.commit(
		{ label: 'Nudge', operations: translateFrames(frames, editor.breakpoint, { x: dx, y: dy }) },
		{ coalesceKey: NUDGE_COALESCE_KEY }
	);
}

export function canShiftLayers(editor: CanvasEditor): boolean {
	return editor.editable && editor.selectedIds.some((id) => editor.stackingOrder.includes(id));
}

export function shiftSelectedLayers(editor: CanvasEditor, shift: LayerShift) {
	if (!editor.layout || !editor.editable) return;
	const order = shiftLayers(editor.stackingOrder, new Set(editor.selectedIds), shift);
	editor.store.commit({
		label: LAYER_SHIFT_LABELS[shift],
		operations: restackLayers(editor.document, order, editor.layout)
	});
}

export function reorderLayers(editor: CanvasEditor, order: readonly NodeId[], label: string) {
	if (!editor.layout || !editor.editable) return;
	editor.store.commit({ label, operations: restackLayers(editor.document, order, editor.layout) });
}

export function insertShape(
	editor: CanvasEditor,
	shape: ShapeKind,
	center: Point = editor.toDesign(editor.viewport.center())
) {
	const root = editor.tree.root;
	if (root === undefined || !editor.editable) return;
	const id = generateUuidV7();
	const node = createShape(editor.document, root, shape, editor.breakpoint, center);
	const children: unknown = editor.document.nodes[root].children;
	const index = Array.isArray(children) ? children.length : 0;
	editor.store.commit({
		label: SHAPE_LABELS[shape],
		operations: [insertNode(root, index, id, node)]
	});
	editor.selection.replace([id]);
}

export function selectAll(editor: CanvasEditor) {
	editor.selection.replace(editor.hitOrder.filter((id) => editor.can(id, 'select')));
}

export function placeSelectedLayers(
	editor: CanvasEditor,
	anchorId: NodeId,
	placement: LayerPlacement
) {
	const order = placeLayers(editor.stackingOrder, new Set(editor.selectedIds), anchorId, placement);
	reorderLayers(editor, order, 'Reorder layers');
}

export function updateFrame(editor: CanvasEditor, id: NodeId, frame: Frame, label: string) {
	if (!editor.editable || !editor.can(id, 'move')) return;
	const rotation = normalizeRotation(frame.rotation ?? 0);
	editor.store.commit({
		label,
		operations: [setFrame(id, editor.breakpoint, canonicalizeFrame({ ...frame, rotation }))]
	});
}

export function updateShapeFill(editor: CanvasEditor, id: NodeId, fill: string) {
	if (!editor.editable || editor.document.nodes[id]?.type !== 'shape') return;
	editor.store.commit({ label: 'Change fill', operations: [setNodeField(id, 'fill', fill)] });
}
