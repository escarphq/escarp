// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { PathPoint } from '#lib/features/documents/types.ts';
import type { Point } from '../canvas/geometry.ts';
import { fitFreehandPath } from './freehand.ts';
import { distanceBetween, measurePathBounds } from './path-geometry.ts';

const TOLERANCE = 1.5;
const CURVE_SAMPLES = 50;

function evaluateSegment(start: PathPoint, end: PathPoint, t: number): Point {
	const u = 1 - t;
	const mix = (axis: 'x' | 'y') =>
		u * u * u * start[axis] +
		3 * u * u * t * (start[axis] + (start.out?.[axis] ?? 0)) +
		3 * u * t * t * (end[axis] + (end.in?.[axis] ?? 0)) +
		t * t * t * end[axis];
	return { x: mix('x'), y: mix('y') };
}

function distanceToSegment(point: Point, start: Point, end: Point): number {
	const x = end.x - start.x;
	const y = end.y - start.y;
	const squaredLength = x * x + y * y;
	const t =
		squaredLength === 0 ? 0 : ((point.x - start.x) * x + (point.y - start.y) * y) / squaredLength;
	const reach = Math.min(Math.max(t, 0), 1);
	return distanceBetween(point, { x: start.x + reach * x, y: start.y + reach * y });
}

function measureDeviation(samples: readonly Point[], path: readonly PathPoint[]): number {
	let deviation = 0;
	for (let segment = 1; segment < path.length; segment += 1) {
		for (let step = 0; step <= CURVE_SAMPLES; step += 1) {
			const point = evaluateSegment(path[segment - 1], path[segment], step / CURVE_SAMPLES);
			let nearest = Infinity;
			for (let index = 1; index < samples.length; index += 1) {
				nearest = Math.min(nearest, distanceToSegment(point, samples[index - 1], samples[index]));
			}
			deviation = Math.max(deviation, nearest);
		}
	}
	return deviation;
}

function createQuickStroke(random: () => number): Point[] {
	let angle = random() * Math.PI * 2;
	let position = { x: 0, y: 0 };
	const samples = [position];
	const count = 4 + Math.floor(random() * 8);
	for (let index = 0; index < count; index += 1) {
		angle += (random() - 0.5) * 2.4;
		const distance = 10 + random() * 50;
		position = {
			x: Math.round(position.x + Math.cos(angle) * distance),
			y: Math.round(position.y + Math.sin(angle) * distance)
		};
		samples.push(position);
	}
	return samples;
}

function createRandom(seed: number): () => number {
	let state = seed;
	return () => {
		state = (state * 16807) % 2147483647;
		return state / 2147483647;
	};
}

describe('fitFreehandPath', () => {
	it('keeps a quick stroke with few samples close to the pointer', () => {
		const samples = [
			{ x: 53, y: 357 },
			{ x: 12, y: 417 },
			{ x: -1, y: 446 },
			{ x: -7, y: 456 },
			{ x: -20, y: 481 }
		];
		const path = fitFreehandPath(samples, TOLERANCE);
		const bounds = measurePathBounds(path, false);

		expect(measureDeviation(samples, path)).toBeLessThan(5);
		expect(bounds.width).toBeLessThan(80);
		expect(bounds.height).toBeLessThan(130);
	});

	it('never strays further from a quick stroke than its sample gaps allow', () => {
		const random = createRandom(7);
		for (let stroke = 0; stroke < 200; stroke += 1) {
			const samples = createQuickStroke(random);
			const gaps = samples.slice(1).map((sample, index) => distanceBetween(sample, samples[index]));
			const path = fitFreehandPath(samples, TOLERANCE);

			expect(measureDeviation(samples, path)).toBeLessThan(Math.max(...gaps) / 4 + 2 * TOLERANCE);
		}
	});

	it('still reduces a slow stroke to few points', () => {
		const samples = Array.from({ length: 400 }, (_, index) => ({
			x: index,
			y: Math.round(60 * Math.sin(index / 60))
		}));
		const path = fitFreehandPath(samples, TOLERANCE);

		expect(path.length).toBeLessThan(15);
		expect(measureDeviation(samples, path)).toBeLessThan(2 * TOLERANCE);
	});

	it('handles clicks, repeated positions and strokes that return to their start', () => {
		const origin = { x: 5, y: 5 };

		expect(fitFreehandPath([origin], TOLERANCE)).toEqual([origin, origin]);
		expect(fitFreehandPath([origin, origin, origin], TOLERANCE)).toEqual([origin, origin]);

		const samples = [origin, { x: 60, y: 5 }, { x: 60, y: 60 }, origin];
		const path = fitFreehandPath(samples, TOLERANCE);
		expect(path.at(-1)).toMatchObject(origin);
		expect(measureDeviation(samples, path)).toBeLessThan(25);
	});
});
