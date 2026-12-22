// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { canonicalizeFrame } from '#lib/features/documents/layout.ts';
import { insertNode, setNodeField } from '#lib/features/documents/operations.ts';
import type { Frame, NodeId, ShapeKind } from '#lib/features/documents/types.ts';
import { deleteNodes } from '../connectors/connections.ts';
import type { CanvasEditor } from './canvas-editor.svelte.ts';
import { describeDuplicateBlocker, duplicateNodes } from './duplicate.ts';
import {
	describeSectionDuplicateBlocker,
	duplicateSection,
	findEnclosingSection
} from './section-duplicate.ts';
import { normalizeRotation, type Point } from './geometry.ts';
import {
	placeLayers,
	restackLayers,
	shiftLayers,
	type LayerPlacement,
	type LayerShift
} from './layers.ts';
import {
	describeGroupBlocker,
	describeUngroupBlocker,
	frameOperations,
	groupNodes,
	groupNodesWithAutoLayout,
	setGroupLayoutMode,
	ungroupNodes,
	updateAutoLayout,
	type AutoLayoutSettings,
	type GroupLayoutMode
} from './grouping.ts';
import { createShape, translateFrames } from './transforms.ts';
import { describeShape } from '../elements/shape-kinds.ts';
import { toInlineLabel } from '../inline-label.ts';

export const LAYER_SHIFT_LABELS: Readonly<Record<LayerShift, string>> = {
	get forward() {
		return m.studio_layer_bring_forward();
	},
	get backward() {
		return m.studio_layer_send_backward();
	},
	get front() {
		return m.studio_layer_bring_to_front();
	},
	get back() {
		return m.studio_layer_send_to_back();
	}
};

const NUDGE_COALESCE_KEY = 'nudge';

export function listDeletableIds(editor: CanvasEditor): NodeId[] {
	return editor.selectedIds.filter((id) => editor.can(id, 'delete'));
}

export function collectMovableFrames(editor: CanvasEditor): Map<NodeId, Frame> {
	const frames = new Map<NodeId, Frame>();
	if (editor.selectionLocked) return frames;
	for (const id of editor.selectedIds) {
		const frame = editor.frameOf(id);
		if (frame && editor.can(id, 'move')) frames.set(id, frame);
	}
	return frames;
}

export function describeDeleteBlocker(editor: CanvasEditor): string | undefined {
	return editor.describeSelectionLock();
}

export function deleteSelection(editor: CanvasEditor) {
	if (editor.selectionLocked) return;
	const ids = listDeletableIds(editor);
	if (ids.length === 0) return;
	editor.store.commit({
		label: m.studio_command_delete(),
		operations: deleteNodes(editor.document, ids)
	});
	editor.selection.clear();
}

export function describeDuplicateSelectionBlocker(editor: CanvasEditor): string | undefined {
	if (editor.readerPreview) return m.studio_blocker_reader_preview_duplicate();
	return describeDuplicateBlocker(editor.document, editor.selectedIds);
}

export function duplicateSelection(editor: CanvasEditor) {
	if (describeDuplicateSelectionBlocker(editor) !== undefined) return;
	const operations = duplicateNodes(editor.document, editor.selectedIds, generateUuidV7);
	if (!editor.store.commit({ label: m.studio_command_duplicate(), operations })) return;
	editor.selection.replace(operations.map((operation) => operation.nodeId));
}

function findSelectedSection(editor: CanvasEditor): NodeId | undefined {
	const { document, tree, selection } = editor;
	const [chosen] = selection.ids;
	if (selection.ids.length === 1 && document.nodes[chosen]?.type === 'section') return chosen;
	return editor.selectedIds.length === 0
		? undefined
		: findEnclosingSection(document, tree, editor.selectedIds);
}

export function describeSectionDuplicateSelectionBlocker(editor: CanvasEditor): string | undefined {
	if (editor.readerPreview) return m.studio_blocker_reader_preview_duplicate();
	return describeSectionDuplicateBlocker(editor.document, findSelectedSection(editor));
}

export function duplicateSelectedSection(editor: CanvasEditor) {
	if (describeSectionDuplicateSelectionBlocker(editor) !== undefined) return;
	const section = findSelectedSection(editor) as NodeId;
	const selected = editor.selection.ids;
	const { operations, copies } = duplicateSection(editor.document, section, generateUuidV7);
	if (!editor.store.commit({ label: m.studio_command_duplicate_section(), operations })) return;
	editor.selection.replace(selected.flatMap((id) => copies.get(id) ?? []));
}

export function nudgeSelection(editor: CanvasEditor, dx: number, dy: number) {
	const frames = collectMovableFrames(editor);
	if (frames.size === 0) return;
	editor.store.commit(
		{
			label: m.studio_history_nudge(),
			operations: translateFrames(frames, editor.breakpoint, { x: dx, y: dy })
		},
		{ coalesceKey: NUDGE_COALESCE_KEY }
	);
}

export function canShiftLayers(editor: CanvasEditor): boolean {
	return (
		editor.editable &&
		!editor.selectionLocked &&
		editor.selectedIds.some((id) => editor.stackingOrder.includes(id))
	);
}

export function describeShiftLayersBlocker(editor: CanvasEditor): string | undefined {
	return editor.describeSelectionLock();
}

export function shiftSelectedLayers(editor: CanvasEditor, shift: LayerShift) {
	if (!canShiftLayers(editor) || !editor.layout) return;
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
	const accepted = editor.store.commit({
		label: m.studio_history_insert_shape({ shape: toInlineLabel(describeShape(shape)) }),
		operations: [insertNode(root, index, id, node)]
	});
	if (accepted) editor.selection.replace([id]);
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
	reorderLayers(editor, order, m.studio_history_reorder_layers());
}

export function updateFrame(editor: CanvasEditor, id: NodeId, frame: Frame, label: string) {
	if (!editor.editable || !editor.can(id, 'move')) return;
	const rotation = normalizeRotation(frame.rotation ?? 0);
	editor.store.commit({
		label,
		operations: frameOperations(
			editor.document,
			id,
			editor.breakpoint,
			canonicalizeFrame({ ...frame, rotation })
		)
	});
}

export function describeGroupSelectionBlocker(editor: CanvasEditor): string | undefined {
	if (editor.readerPreview) return m.studio_blocker_reader_preview_group();
	if (editor.selectionLocked) return m.studio_blocker_locked();
	return describeGroupBlocker(editor.document, editor.selectedIds);
}

export function groupSelection(editor: CanvasEditor) {
	if (describeGroupSelectionBlocker(editor) !== undefined) return;
	const id = generateUuidV7();
	const accepted = editor.store.commit({
		label: m.studio_history_group(),
		operations: groupNodes(editor.document, editor.selectedIds, id)
	});
	if (accepted) editor.selection.replace([id]);
}

export function addAutoLayoutToSelection(editor: CanvasEditor) {
	if (describeGroupSelectionBlocker(editor) !== undefined) return;
	const id = generateUuidV7();
	const accepted = editor.store.commit({
		label: m.studio_command_add_auto_layout(),
		operations: groupNodesWithAutoLayout(editor.document, editor.selectedIds, id, 'row')
	});
	if (accepted) editor.selection.replace([id]);
}

export function describeUngroupSelectionBlocker(editor: CanvasEditor): string | undefined {
	if (editor.readerPreview) return m.studio_blocker_reader_preview_ungroup();
	if (editor.selectionLocked) return m.studio_blocker_locked();
	return describeUngroupBlocker(editor.document, editor.selectedIds);
}

export function ungroupSelection(editor: CanvasEditor) {
	if (describeUngroupSelectionBlocker(editor) !== undefined) return;
	const groups = editor.selectedIds.filter((id) => editor.document.nodes[id]?.type === 'group');
	const children = groups.flatMap((id) => editor.tree.children.get(id) ?? []);
	const operations = ungroupNodes(editor.document, groups, generateUuidV7);
	if (editor.store.commit({ label: m.studio_command_ungroup(), operations }))
		editor.selection.replace(children);
}

function measureChildBoxes(editor: CanvasEditor, groupId: NodeId) {
	const group = editor.boxes.get(groupId);
	const boxes = new Map<NodeId, { x: number; y: number; width: number; height: number }>();
	if (!group) return boxes;
	for (const child of editor.tree.children.get(groupId) ?? []) {
		const box = editor.boxes.get(child);
		if (box) {
			boxes.set(child, {
				x: box.x - group.x,
				y: box.y - group.y,
				width: box.width,
				height: box.height
			});
		}
	}
	return boxes;
}

const LAYOUT_MODE_LABELS: Readonly<Record<GroupLayoutMode, string>> = {
	get free() {
		return m.studio_layout_use_free();
	},
	get row() {
		return m.studio_layout_use_row();
	},
	get column() {
		return m.studio_layout_use_column();
	},
	get flow() {
		return m.studio_layout_use_flow();
	}
};

export function describeGroupLayoutBlocker(editor: CanvasEditor, id: NodeId): string | undefined {
	return editor.isLocked(id) ? m.studio_blocker_locked() : undefined;
}

export function changeGroupLayoutMode(editor: CanvasEditor, id: NodeId, mode: GroupLayoutMode) {
	if (describeGroupLayoutBlocker(editor, id) !== undefined) return;
	const box = editor.boxes.get(id);
	const frame = editor.frameOf(id);
	const size = frame ?? box;
	const operations = setGroupLayoutMode(editor.document, id, editor.breakpoint, mode, {
		size: size && { width: size.width, height: size.height },
		childBoxes: measureChildBoxes(editor, id)
	});
	if (operations.length > 0) editor.store.commit({ label: LAYOUT_MODE_LABELS[mode], operations });
}

export function changeAutoLayout(
	editor: CanvasEditor,
	id: NodeId,
	settings: Partial<AutoLayoutSettings>
) {
	if (describeGroupLayoutBlocker(editor, id) !== undefined) return;
	const operations = updateAutoLayout(editor.document, id, editor.breakpoint, settings);
	if (operations.length > 0)
		editor.store.commit({ label: m.studio_history_change_auto_layout(), operations });
}

export function updateShapeFill(editor: CanvasEditor, id: NodeId, fill: string) {
	if (!editor.editable || editor.document.nodes[id]?.type !== 'shape') return;
	editor.store.commit({
		label: m.studio_history_change_fill(),
		operations: [setNodeField(id, 'fill', fill)]
	});
}
