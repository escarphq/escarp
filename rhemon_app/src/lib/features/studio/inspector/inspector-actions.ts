// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import { canonicalizeFrame } from '#lib/features/documents/layout.ts';
import { acceptsStyleGroup } from '#lib/features/documents/node-style.ts';
import { setFrame, setNodeField, type Operation } from '#lib/features/documents/operations.ts';
import type { AssetId, Frame, NodeId, ShapeKind } from '#lib/features/documents/types.ts';
import { collectMovableFrames } from '../canvas/actions.ts';
import type { CanvasEditor } from '../canvas/canvas-editor.svelte.ts';
import { boundingRect, normalizeRotation, type Point, type Rect } from '../canvas/geometry.ts';
import { readStyle, replaceStyleGroup } from '../style/style-edit.ts';
import {
	alignRects,
	distributeRects,
	selectionBounds,
	type Alignment,
	type DistributionAxis
} from './alignment.ts';
import { FRAME_FIELD_LABELS, setFrameField, type FrameField } from './frame-fields.ts';

export const ALIGNMENT_LABELS: Readonly<Record<Alignment, string>> = {
	get left() {
		return m.studio_align_left();
	},
	get center() {
		return m.studio_align_horizontal_centers();
	},
	get right() {
		return m.studio_align_right();
	},
	get top() {
		return m.studio_align_top();
	},
	get middle() {
		return m.studio_align_vertical_centers();
	},
	get bottom() {
		return m.studio_align_bottom();
	}
};

export const DISTRIBUTION_LABELS: Readonly<Record<DistributionAxis, string>> = {
	get horizontal() {
		return m.studio_distribute_horizontally();
	},
	get vertical() {
		return m.studio_distribute_vertically();
	}
};

function frameOperation(editor: CanvasEditor, id: NodeId, frame: Frame): Operation {
	const rotation = normalizeRotation(frame.rotation ?? 0);
	return setFrame(id, editor.breakpoint, canonicalizeFrame({ ...frame, rotation }));
}

export function commitFrames(
	editor: CanvasEditor,
	frames: ReadonlyMap<NodeId, Frame>,
	label: string,
	coalesceKey?: string
) {
	if (!editor.editable || frames.size === 0) return;
	const operations = [...frames].map(([id, frame]) => frameOperation(editor, id, frame));
	editor.store.commit({ label, operations }, { coalesceKey });
}

export function updateSelectedFrames(
	editor: CanvasEditor,
	field: FrameField,
	value: number,
	keepProportions: boolean
) {
	const frames = collectMovableFrames(editor);
	const next = new Map(
		[...frames].map(([id, frame]) => [id, setFrameField(frame, field, value, keepProportions)])
	);
	const ids = [...frames.keys()].join(',');
	commitFrames(editor, next, FRAME_FIELD_LABELS[field], `inspector-${field}-${ids}`);
}

function measureLayoutRects(editor: CanvasEditor, frames: ReadonlyMap<NodeId, Frame>) {
	const rects = new Map<NodeId, Rect>();
	for (const [id, frame] of frames) {
		const measured = editor.boxes.get(id)?.height ?? 0;
		rects.set(
			id,
			boundingRect({
				x: frame.x,
				y: frame.y,
				width: frame.width,
				height: Math.max(frame.height, measured),
				rotation: frame.rotation ?? 0
			})
		);
	}
	return rects;
}

function commitOffsets(
	editor: CanvasEditor,
	frames: ReadonlyMap<NodeId, Frame>,
	offsets: ReadonlyMap<NodeId, Point>,
	label: string
) {
	const next = new Map<NodeId, Frame>();
	for (const [id, offset] of offsets) {
		const frame = frames.get(id);
		if (!frame || (offset.x === 0 && offset.y === 0)) continue;
		next.set(id, { ...frame, x: frame.x + offset.x, y: frame.y + offset.y });
	}
	commitFrames(editor, next, label);
}

export function canAlignSelection(editor: CanvasEditor): boolean {
	return editor.editable && collectMovableFrames(editor).size > 0;
}

export function alignSelection(editor: CanvasEditor, alignment: Alignment) {
	const frames = collectMovableFrames(editor);
	const rects = measureLayoutRects(editor, frames);
	const target = rects.size === 1 && editor.canvasArea ? editor.canvasArea : selectionBounds(rects);
	if (!target) return;
	commitOffsets(editor, frames, alignRects(rects, target, alignment), ALIGNMENT_LABELS[alignment]);
}

export function distributeSelection(editor: CanvasEditor, axis: DistributionAxis) {
	const frames = collectMovableFrames(editor);
	const rects = measureLayoutRects(editor, frames);
	commitOffsets(editor, frames, distributeRects(rects, axis), DISTRIBUTION_LABELS[axis]);
}

function fillTransaction(editor: CanvasEditor, fills: ReadonlyMap<NodeId, string | undefined>) {
	const operations = [...fills]
		.filter(([id]) => editor.document.nodes[id]?.type === 'shape')
		.map(([id, fill]) => setNodeField(id, 'fill', fill));
	return { label: m.studio_history_change_fill(), operations };
}

export function previewShapeFills(editor: CanvasEditor, fills: ReadonlyMap<NodeId, string>) {
	if (!editor.editable) return;
	editor.store.preview(fillTransaction(editor, fills));
}

export function commitShapeFills(
	editor: CanvasEditor,
	fills: ReadonlyMap<NodeId, string | undefined>
) {
	if (!editor.editable) return;
	editor.store.commit(fillTransaction(editor, fills));
}

export function changeShapeKinds(editor: CanvasEditor, ids: readonly NodeId[], shape: ShapeKind) {
	const operations = ids.flatMap((id) => {
		const node = editor.document.nodes[id];
		if (node?.type !== 'shape' || node.shape === shape) return [];
		const changed = setNodeField(id, 'shape', shape);
		const style = readStyle(node);
		if (style.radius === undefined || acceptsStyleGroup({ ...node, shape }, 'radius')) {
			return [changed];
		}
		return [changed, setNodeField(id, 'style', replaceStyleGroup(style, 'radius', undefined))];
	});
	editor.store.commit({ label: m.studio_history_change_shape(), operations });
}

export function setFigureAlt(editor: CanvasEditor, id: NodeId, alt: string) {
	const node = editor.document.nodes[id];
	if (node?.type !== 'figure' || node.decorative === true || node.alt === alt) return;
	editor.store.commit({
		label: m.studio_history_change_alt(),
		operations: [setNodeField(id, 'alt', alt)]
	});
}

export function replaceFigureMedia(editor: CanvasEditor, id: NodeId, media: AssetId) {
	const node = editor.document.nodes[id];
	if (node?.type !== 'figure' || node.media === media) return;
	const description = node.decorative === true ? [] : [setNodeField(id, 'alt', '')];
	const crop = node.crop === undefined ? [] : [setNodeField(id, 'crop', undefined)];
	editor.store.commit({
		label: m.studio_history_replace_image(),
		operations: [setNodeField(id, 'media', media), ...description, ...crop]
	});
}

export function setFigureDecorative(editor: CanvasEditor, id: NodeId, decorative: boolean) {
	const node = editor.document.nodes[id];
	if (node?.type !== 'figure') return;
	const operations = decorative
		? [setNodeField(id, 'decorative', true), setNodeField(id, 'alt', '')]
		: [setNodeField(id, 'decorative', undefined)];
	editor.store.commit({
		label: decorative ? m.studio_history_mark_decorative() : m.studio_history_mark_informative(),
		operations
	});
}
