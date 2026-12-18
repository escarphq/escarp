// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { boxCorners } from './geometry.ts';
import { RESIZE_HANDLES, resizeBox, resizeCursor, type ResizeOptions } from './resize.ts';

const FREE: ResizeOptions = { keepAspectRatio: false, fromCenter: false, minSize: 8 };
const start = { x: 100, y: 100, width: 200, height: 100, rotation: 0 };

function handle(id: string) {
	const found = RESIZE_HANDLES.find((candidate) => candidate.id === id);
	if (!found) throw new Error(`Unknown handle ${id}`);
	return found;
}

describe('resizeBox', () => {
	it('moves only the dragged edges', () => {
		expect(resizeBox(start, handle('se'), { x: 20, y: 10 }, FREE)).toEqual({
			x: 100,
			y: 100,
			width: 220,
			height: 110,
			rotation: 0
		});
		expect(resizeBox(start, handle('nw'), { x: 20, y: 10 }, FREE)).toEqual({
			x: 120,
			y: 110,
			width: 180,
			height: 90,
			rotation: 0
		});
		expect(resizeBox(start, handle('e'), { x: 20, y: 50 }, FREE).height).toBe(100);
	});

	it('keeps the aspect ratio when asked', () => {
		const options = { ...FREE, keepAspectRatio: true };

		expect(resizeBox(start, handle('se'), { x: 100, y: 0 }, options)).toEqual({
			x: 100,
			y: 100,
			width: 300,
			height: 150,
			rotation: 0
		});
		const edge = resizeBox(start, handle('s'), { x: 0, y: 50 }, options);
		expect(edge.width).toBe(300);
		expect(edge.height).toBe(150);
		expect(edge.x + edge.width / 2).toBe(200);
	});

	it('resizes symmetrically from the center', () => {
		expect(resizeBox(start, handle('e'), { x: 10, y: 0 }, { ...FREE, fromCenter: true })).toEqual({
			x: 90,
			y: 100,
			width: 220,
			height: 100,
			rotation: 0
		});
	});

	it('keeps the opposite corner of a rotated box in place', () => {
		const rotated = { ...start, rotation: 30 };
		const [, , , bottomLeft] = boxCorners(rotated);
		const resized = resizeBox(rotated, handle('ne'), { x: 15, y: -20 }, FREE);
		const [, , , resizedBottomLeft] = boxCorners(resized);

		expect(resizedBottomLeft.x).toBeCloseTo(bottomLeft.x);
		expect(resizedBottomLeft.y).toBeCloseTo(bottomLeft.y);
		expect(resized.rotation).toBe(30);
	});

	it('never shrinks below the minimum size', () => {
		const collapsed = resizeBox(start, handle('se'), { x: -500, y: -500 }, FREE);

		expect(collapsed.width).toBe(8);
		expect(collapsed.height).toBe(8);
		expect(collapsed.x).toBe(100);

		const locked = resizeBox(
			start,
			handle('se'),
			{ x: -500, y: 0 },
			{ ...FREE, keepAspectRatio: true }
		);
		expect(locked.height).toBe(8);
		expect(locked.width).toBe(16);
	});
});

describe('resizeCursor', () => {
	it('follows the rotation of the box', () => {
		expect(resizeCursor(handle('e'), 0)).toBe('ew-resize');
		expect(resizeCursor(handle('e'), 90)).toBe('ns-resize');
		expect(resizeCursor(handle('se'), 0)).toBe('nwse-resize');
		expect(resizeCursor(handle('ne'), 0)).toBe('nesw-resize');
	});
});
