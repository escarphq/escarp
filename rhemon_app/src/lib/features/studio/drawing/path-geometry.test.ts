// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { PathPoint } from '#lib/features/documents/types.ts';
import { fitFreehandPath } from './freehand.ts';
import {
	insertPathPoint,
	isInsidePath,
	isSmoothPoint,
	locateOnPath,
	measurePathBounds,
	movePathHandle,
	sharpenPathPoint,
	smoothPathPoint
} from './path-geometry.ts';

const ARC: PathPoint[] = [
	{ x: 0, y: 0, out: { x: 0, y: -40 } },
	{ x: 100, y: 0, in: { x: 0, y: -40 } }
];
const SQUARE: PathPoint[] = [
	{ x: 0, y: 0 },
	{ x: 10, y: 0 },
	{ x: 10, y: 10 },
	{ x: 0, y: 10 }
];

describe('path geometry', () => {
	it('measures curves instead of their control points', () => {
		expect(measurePathBounds(ARC, false)).toEqual({ x: 0, y: -30, width: 100, height: 30 });
	});

	it('adds a point without changing the curve', () => {
		const location = locateOnPath(ARC, false, { x: 50, y: -60 })!;
		const points = insertPathPoint(ARC, { segment: 0, t: 0.3 });

		expect(location.point.x).toBeCloseTo(50, 1);
		expect(location.point.y).toBeCloseTo(-30, 1);
		expect(points).toHaveLength(3);
		expect(isSmoothPoint(points[1])).toBe(true);
		const bounds = measurePathBounds(points, false);
		expect(bounds.y).toBeCloseTo(-30);
		expect(bounds.height).toBeCloseTo(30);
		for (let x = 5; x < 100; x += 10) {
			const original = locateOnPath(ARC, false, { x, y: -20 })!.point;
			expect(locateOnPath(points, false, original)!.distance).toBeLessThan(0.05);
		}
	});

	it('adds points to the closing segment', () => {
		const points = insertPathPoint(SQUARE, { segment: 3, t: 0.5 });

		expect(points.at(-1)).toEqual({ x: 0, y: 5 });
		expect(isInsidePath(points, { x: 5, y: 5 })).toBe(true);
		expect(isInsidePath(points, { x: 15, y: 5 })).toBe(false);
	});

	it('mirrors handles of smooth points and breaks them on request', () => {
		const smooth = smoothPathPoint(SQUARE, true, 1);
		const target = { x: smooth[1].x + 6, y: smooth[1].y };
		const mirrored = movePathHandle(smooth, 1, 'out', target, true);
		const broken = movePathHandle(smooth, 1, 'out', target, false);

		expect(isSmoothPoint(smooth[1])).toBe(true);
		expect(mirrored[1].in!.y).toBeCloseTo(0);
		expect(isSmoothPoint(mirrored[1])).toBe(true);
		expect(broken[1].in).toEqual(smooth[1].in);
		expect(sharpenPathPoint(smooth, 1)[1]).toEqual(SQUARE[1]);
	});
});

describe('freehand fitting', () => {
	it('turns many samples into a few smooth points close to the drawing', () => {
		const samples = Array.from({ length: 400 }, (_, index) => {
			const angle = (index / 399) * Math.PI * 1.9;
			return { x: Math.round(Math.cos(angle) * 80), y: Math.round(Math.sin(angle) * 80) };
		});
		const path = fitFreehandPath(samples, 1.5);

		expect(path.length).toBeLessThan(14);
		for (const sample of samples) {
			expect(locateOnPath(path, false, sample)!.distance).toBeLessThan(2.5);
		}
	});

	it('keeps taps, straight lines and repeated samples valid', () => {
		expect(fitFreehandPath([{ x: 3, y: 4 }], 1)).toEqual([
			{ x: 3, y: 4 },
			{ x: 3, y: 4 }
		]);
		expect(
			fitFreehandPath(
				[
					{ x: 0, y: 0 },
					{ x: 0, y: 0 },
					{ x: 9, y: 0 }
				],
				1
			)
		).toHaveLength(2);
		const back = fitFreehandPath(
			[0, 10, 20, 30, 20, 10, 0].map((x) => ({ x, y: 0 })),
			1
		);
		expect(back.flatMap((point) => [point.x, point.y]).every(Number.isFinite)).toBe(true);
		expect(measurePathBounds(back, false).width).toBeGreaterThan(25);
	});

	it('never exceeds the point limit', () => {
		const noise = Array.from({ length: 2500 }, (_, index) => ({
			x: index % 2 === 0 ? 0 : 50,
			y: (index * 7919) % 400
		}));

		expect(fitFreehandPath(noise, 0.5).length).toBeLessThanOrEqual(2000);
	});
});
