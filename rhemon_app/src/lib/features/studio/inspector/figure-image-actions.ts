// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import {
	canonicalizeCrop,
	FULL_CROP,
	measureCropAspectRatio,
	resolveImageCrop,
	setCropCenter,
	setCropZoom
} from '#lib/features/documents/image-crop.ts';
import { setNodeField } from '#lib/features/documents/operations.ts';
import type { Frame, ImageCrop, ImageFit, NodeId } from '#lib/features/documents/types.ts';
import type { CanvasEditor } from '../canvas/canvas-editor.svelte.ts';
import { CREDIT_HEIGHT } from '../media/figures.ts';
import { commitFrames } from './inspector-actions.ts';

const CROP_COALESCE_PREFIX = 'crop:';

export function fitFrameHeight(frame: Frame, ratio: number, chromeHeight: number): Frame {
	return { ...frame, height: Math.max(1, Math.round(frame.width / ratio + chromeHeight)) };
}

export function readFigureCrop(editor: CanvasEditor, id: NodeId): ImageCrop {
	return resolveImageCrop(editor.document.nodes[id]?.crop) ?? FULL_CROP;
}

function commitCrop(editor: CanvasEditor, id: NodeId, crop: ImageCrop | undefined, label: string) {
	if (editor.document.nodes[id]?.type !== 'figure') return;
	editor.store.commit(
		{ label, operations: [setNodeField(id, 'crop', crop && canonicalizeCrop(crop))] },
		{ coalesceKey: `${CROP_COALESCE_PREFIX}${id}` }
	);
}

export function setFigureCropZoom(editor: CanvasEditor, id: NodeId, zoom: number) {
	commitCrop(
		editor,
		id,
		setCropZoom(readFigureCrop(editor, id), zoom),
		m.studio_history_adjust_crop()
	);
}

export function setFigureCropCenter(
	editor: CanvasEditor,
	id: NodeId,
	axis: 'x' | 'y',
	value: number
) {
	const crop = readFigureCrop(editor, id);
	const center = { x: crop.x + crop.width / 2, y: crop.y + crop.height / 2, [axis]: value };
	commitCrop(editor, id, setCropCenter(crop, center), m.studio_history_adjust_crop());
}

export function resetFigureCrop(editor: CanvasEditor, id: NodeId) {
	if (editor.document.nodes[id]?.crop === undefined) return;
	editor.store.commit({
		label: m.studio_history_reset_crop(),
		operations: [setNodeField(id, 'crop', undefined)]
	});
}

export function setFigureFit(editor: CanvasEditor, id: NodeId, fit: ImageFit) {
	const node = editor.document.nodes[id];
	if (node?.type !== 'figure') return;
	editor.store.commit({
		label: m.studio_history_change_image_fit(),
		operations: [setNodeField(id, 'fit', fit === 'contain' ? 'contain' : undefined)]
	});
}

export function fitFrameToImage(
	editor: CanvasEditor,
	id: NodeId,
	imageRatio: number,
	chromeHeight: number = CREDIT_HEIGHT
) {
	const frame = editor.frameOf(id);
	if (!frame) return;
	const ratio = measureCropAspectRatio(readFigureCrop(editor, id), imageRatio);
	commitFrames(
		editor,
		new Map([[id, fitFrameHeight(frame, ratio, chromeHeight)]]),
		m.studio_history_fit_frame_to_image()
	);
}
