// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { collectSnapLines, snapAxis, snapMovingRect } from './snapping.ts';

const canvas = { x: 0, y: 0, width: 1200, height: 1000 };
const target = { x: 400, y: 300, width: 200, height: 100 };

describe('snapMovingRect', () => {
	const lines = collectSnapLines([canvas, target]);

	it('aligns edges and centers within the threshold and reports guides', () => {
		const moving = { x: 403, y: 600, width: 100, height: 50 };
		const snap = snapMovingRect(moving, lines, { threshold: 5, gridSize: undefined });

		expect(snap.offset).toEqual({ x: -3, y: 0 });
		expect(snap.guides).toEqual([
			{ axis: 'x', position: 400, start: 300, end: 650 },
			{ axis: 'x', position: 500, start: 300, end: 650 }
		]);
	});

	it('snaps to the canvas center', () => {
		const moving = { x: 548, y: 10, width: 100, height: 50 };
		const snap = snapMovingRect(moving, lines, { threshold: 5, gridSize: undefined });

		expect(snap.offset.x).toBe(2);
		expect(snap.guides.map((guide) => guide.position)).toContain(600);
	});

	it('falls back to the grid when no guide is close', () => {
		const moving = { x: 203, y: 701, width: 37, height: 13 };
		const snap = snapMovingRect(moving, lines, { threshold: 1, gridSize: 8 });

		expect(snap.offset).toEqual({ x: -3, y: 3 });
		expect(snap.guides).toEqual([]);
	});

	it('leaves rectangles alone that are far from every line', () => {
		const snap = snapMovingRect({ x: 203, y: 701, width: 37, height: 13 }, lines, {
			threshold: 1,
			gridSize: undefined
		});

		expect(snap.offset).toEqual({ x: 0, y: 0 });
	});
});

describe('snapAxis', () => {
	it('picks the closest line among several positions', () => {
		const lines = collectSnapLines([target]).y;

		expect(snapAxis([295, 352], lines, 6)?.offset).toBe(-2);
		expect(snapAxis([10], lines, 6)).toBeUndefined();
	});
});
