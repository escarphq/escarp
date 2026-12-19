// SPDX-License-Identifier: AGPL-3.0-only

import { boxCenter, rotatePoint, toDegrees, type Box, type Point } from './geometry.ts';

export type HandleDirection = -1 | 0 | 1;

export interface ResizeHandle {
	id: string;
	label: string;
	x: HandleDirection;
	y: HandleDirection;
}

export interface ResizeOptions {
	keepAspectRatio: boolean;
	fromCenter: boolean;
	minSize: number;
}

export const RESIZE_HANDLES: readonly ResizeHandle[] = [
	{ id: 'nw', label: 'top left', x: -1, y: -1 },
	{ id: 'n', label: 'top', x: 0, y: -1 },
	{ id: 'ne', label: 'top right', x: 1, y: -1 },
	{ id: 'e', label: 'right', x: 1, y: 0 },
	{ id: 'se', label: 'bottom right', x: 1, y: 1 },
	{ id: 's', label: 'bottom', x: 0, y: 1 },
	{ id: 'sw', label: 'bottom left', x: -1, y: 1 },
	{ id: 'w', label: 'left', x: -1, y: 0 }
];

const RESIZE_CURSORS = ['ew-resize', 'nwse-resize', 'ns-resize', 'nesw-resize'] as const;
const CURSOR_SECTOR = 45;

export function resizeCursor(handle: ResizeHandle, rotation: number): string {
	const angle = toDegrees(Math.atan2(handle.y, handle.x)) + rotation;
	const sector = Math.round(angle / CURSOR_SECTOR);
	return RESIZE_CURSORS[
		((sector % RESIZE_CURSORS.length) + RESIZE_CURSORS.length) % RESIZE_CURSORS.length
	];
}

function scaleDimension(
	size: number,
	direction: HandleDirection,
	delta: number,
	fromCenter: boolean
) {
	if (direction === 0) return size;
	return size + direction * delta * (fromCenter ? 2 : 1);
}

function keepAspectRatio(start: Box, handle: ResizeHandle, width: number, height: number) {
	const widthScale = width / start.width;
	const heightScale = height / start.height;
	if (handle.y === 0) return { width, height: start.height * widthScale };
	if (handle.x === 0) return { width: start.width * heightScale, height };
	const scale = Math.abs(widthScale - 1) >= Math.abs(heightScale - 1) ? widthScale : heightScale;
	return { width: start.width * scale, height: start.height * scale };
}

function clampSize(start: Box, size: { width: number; height: number }, options: ResizeOptions) {
	if (!options.keepAspectRatio) {
		return {
			width: Math.max(size.width, options.minSize),
			height: Math.max(size.height, options.minSize)
		};
	}
	const minScale = options.minSize / Math.min(start.width, start.height);
	const scale = Math.max(size.width / start.width, minScale);
	return { width: start.width * scale, height: start.height * scale };
}

export function resizeBox(
	start: Box,
	handle: ResizeHandle,
	delta: Point,
	options: ResizeOptions
): Box {
	const local = rotatePoint(delta, -start.rotation);
	let width = scaleDimension(start.width, handle.x, local.x, options.fromCenter);
	let height = scaleDimension(start.height, handle.y, local.y, options.fromCenter);
	if (options.keepAspectRatio) ({ width, height } = keepAspectRatio(start, handle, width, height));
	({ width, height } = clampSize(start, { width, height }, options));

	const startCenter = boxCenter(start);
	let center = startCenter;
	if (!options.fromCenter) {
		const startAnchor = rotatePoint(
			{ x: (-handle.x * start.width) / 2, y: (-handle.y * start.height) / 2 },
			start.rotation
		);
		const nextAnchor = rotatePoint(
			{ x: (-handle.x * width) / 2, y: (-handle.y * height) / 2 },
			start.rotation
		);
		center = {
			x: startCenter.x + startAnchor.x - nextAnchor.x,
			y: startCenter.y + startAnchor.y - nextAnchor.y
		};
	}
	return {
		x: center.x - width / 2,
		y: center.y - height / 2,
		width,
		height,
		rotation: start.rotation
	};
}
