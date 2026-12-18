// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	collectSnapTargets,
	constrainToAxis,
	resizeFrame,
	rotateFrame,
	snapMoveOffset,
	snapResizedBox
} from './gestures.ts';
import { RESIZE_HANDLES } from './resize.ts';

const canvas = { x: 0, y: 0, width: 1200, height: 1000 };
const boxes = new Map([
	['moving', { x: 100, y: 100, width: 100, height: 50, rotation: 0 }],
	['other', { x: 400, y: 300, width: 200, height: 100, rotation: 0 }]
]);
const east = RESIZE_HANDLES.find((handle) => handle.id === 'e')!;

describe('collectSnapTargets', () => {
	it('ignores the moving elements', () => {
		const lines = collectSnapTargets(boxes, ['moving'], canvas, []);

		expect(lines.x.map((line) => line.position)).toEqual([0, 600, 1200, 400, 500, 600]);
	});

	it('adds ruler guides across the canvas', () => {
		const lines = collectSnapTargets(boxes, ['moving'], canvas, [
			{ axis: 'x', position: 250 },
			{ axis: 'y', position: 90 }
		]);

		expect(lines.x.at(-1)).toEqual({ position: 250, start: 0, end: 1000 });
		expect(lines.y.at(-1)).toEqual({ position: 90, start: 0, end: 1200 });
	});
});

describe('snapMoveOffset', () => {
	it('adds the snapping correction to the pointer offset', () => {
		const lines = collectSnapTargets(boxes, ['moving'], canvas, []);
		const snapped = snapMoveOffset(
			{ x: 100, y: 100, width: 100, height: 50 },
			{ x: 297, y: 0 },
			{ lines, threshold: 4, gridSize: undefined }
		);

		expect(snapped.offset).toEqual({ x: 300, y: 0 });
		expect(snapped.guides[0]).toMatchObject({ axis: 'x', position: 400 });
	});
});

describe('constrainToAxis', () => {
	it('keeps the dominant axis', () => {
		expect(constrainToAxis({ x: 10, y: -4 })).toEqual({ x: 10, y: 0 });
		expect(constrainToAxis({ x: 3, y: -4 })).toEqual({ x: 0, y: -4 });
	});
});

describe('snapResizedBox', () => {
	const lines = collectSnapTargets(boxes, ['moving'], canvas, []);

	it('snaps the dragged edge to nearby lines', () => {
		const snapped = snapResizedBox({ x: 100, y: 100, width: 297, height: 50, rotation: 0 }, east, {
			lines,
			threshold: 4,
			gridSize: undefined
		});

		expect(snapped.box.width).toBe(300);
		expect(snapped.box.x).toBe(100);
		expect(snapped.guides).toHaveLength(1);
	});

	it('snaps the dragged edge to ruler guides', () => {
		const guided = collectSnapTargets(boxes, ['moving'], canvas, [{ axis: 'x', position: 250 }]);
		const snapped = snapResizedBox({ x: 100, y: 100, width: 146, height: 50, rotation: 0 }, east, {
			lines: guided,
			threshold: 6,
			gridSize: 8
		});

		expect(snapped.box.width).toBe(150);
		expect(snapped.guides).toEqual([{ axis: 'x', position: 250, start: 0, end: 1000 }]);
	});

	it('falls back to the grid and leaves rotated boxes alone', () => {
		const box = { x: 100, y: 100, width: 205, height: 50, rotation: 0 };

		expect(snapResizedBox(box, east, { lines, threshold: 1, gridSize: 8 }).box.width).toBe(204);
		expect(
			snapResizedBox({ ...box, rotation: 10 }, east, { lines, threshold: 50, gridSize: 8 }).box
		).toEqual({ ...box, rotation: 10 });
	});
});

describe('resizeFrame', () => {
	it('keeps the minimum height of text when only the width changes', () => {
		const frame = { x: 0, y: 0, width: 300, height: 100, z: 1, note: 'kept' };
		const start = { x: 0, y: 0, width: 300, height: 180, rotation: 0 };

		expect(resizeFrame(frame, start, { ...start, width: 250.4 })).toEqual({
			x: 0,
			y: 0,
			width: 250,
			height: 100,
			z: 1,
			note: 'kept'
		});
		expect(resizeFrame(frame, start, { ...start, height: 200 }).height).toBe(200);
	});
});

describe('rotateFrame', () => {
	const frame = { x: 0, y: 0, width: 100, height: 100, z: 0, rotation: 10 };
	const center = { x: 50, y: 50 };

	it('adds the angle swept by the pointer to the start rotation', () => {
		expect(rotateFrame(frame, center, { x: 50, y: 0 }, { x: 100, y: 50 }, undefined).rotation).toBe(
			100
		);
	});

	it('snaps to steps and omits a zero rotation', () => {
		const snapped = rotateFrame(frame, center, { x: 50, y: 0 }, { x: 40, y: 0 }, 15);

		expect(snapped.rotation).toBeUndefined();
	});
});
