// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import type { Frame } from '#lib/features/documents/types.ts';

export type FrameField = 'x' | 'y' | 'width' | 'height' | 'rotation';

export interface SharedValue {
	value: number | undefined;
	mixed: boolean;
}

export const MIN_FRAME_SIZE = 1;

export const FRAME_FIELD_LABELS: Readonly<Record<FrameField, string>> = {
	get x() {
		return m.studio_history_move();
	},
	get y() {
		return m.studio_history_move();
	},
	get width() {
		return m.studio_history_resize();
	},
	get height() {
		return m.studio_history_resize();
	},
	get rotation() {
		return m.studio_history_rotate();
	}
};

export function readFrameField(frame: Frame, field: FrameField): number {
	return field === 'rotation' ? (frame.rotation ?? 0) : frame[field];
}

export function readSharedValue(frames: readonly Frame[], field: FrameField): SharedValue {
	if (frames.length === 0) return { value: undefined, mixed: false };
	const values = frames.map((frame) => readFrameField(frame, field));
	const mixed = values.some((value) => value !== values[0]);
	return { value: mixed ? undefined : values[0], mixed };
}

function scaleOther(frame: Frame, field: 'width' | 'height', value: number): number {
	const other = field === 'width' ? 'height' : 'width';
	if (frame[field] <= 0) return frame[other];
	return Math.max(MIN_FRAME_SIZE, Math.round((value * frame[other]) / frame[field]));
}

export function setFrameField(
	frame: Frame,
	field: FrameField,
	value: number,
	keepProportions = false
): Frame {
	if (field === 'rotation') return { ...frame, rotation: value };
	if (field === 'x' || field === 'y') return { ...frame, [field]: value };
	const size = Math.max(MIN_FRAME_SIZE, value);
	if (!keepProportions) return { ...frame, [field]: size };
	const other = field === 'width' ? 'height' : 'width';
	return { ...frame, [field]: size, [other]: scaleOther(frame, field, size) };
}
