// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	boundingRect,
	containsPoint,
	measureAngle,
	normalizeRotation,
	rectsIntersect,
	snapRotation,
	snapToGrid,
	unionRects
} from './geometry.ts';

describe('containsPoint', () => {
	const box = { x: 0, y: 0, width: 200, height: 20, rotation: 0 };

	it('hits unrotated boxes inside their edges', () => {
		expect(containsPoint(box, { x: 199, y: 19 })).toBe(true);
		expect(containsPoint(box, { x: 100, y: 25 })).toBe(false);
	});

	it('tests rotated boxes in their own coordinate system', () => {
		const rotated = { ...box, rotation: 90 };

		expect(containsPoint(rotated, { x: 100, y: 90 })).toBe(true);
		expect(containsPoint(rotated, { x: 5, y: 10 })).toBe(false);
		expect(containsPoint({ ...box, rotation: 45 }, { x: 170, y: 10 })).toBe(false);
	});
});

describe('boundingRect', () => {
	it('encloses the corners of a rotated box', () => {
		const rect = boundingRect({ x: 0, y: 0, width: 100, height: 100, rotation: 45 });
		const diagonal = Math.SQRT2 * 100;

		expect(rect.width).toBeCloseTo(diagonal);
		expect(rect.height).toBeCloseTo(diagonal);
		expect(rect.x).toBeCloseTo(50 - diagonal / 2);
	});
});

describe('rectangles', () => {
	it('unites and intersects rectangles', () => {
		const a = { x: 0, y: 0, width: 10, height: 10 };
		const b = { x: 20, y: 5, width: 10, height: 10 };

		expect(unionRects([a, b])).toEqual({ x: 0, y: 0, width: 30, height: 15 });
		expect(unionRects([])).toBeUndefined();
		expect(rectsIntersect(a, b)).toBe(false);
		expect(rectsIntersect(a, { x: 5, y: 5, width: 1, height: 1 })).toBe(true);
	});
});

describe('rotation', () => {
	it('normalizes angles into the half-open range from -180 to 180', () => {
		expect(normalizeRotation(190)).toBe(-170);
		expect(normalizeRotation(-180)).toBe(180);
		expect(normalizeRotation(540)).toBe(180);
		expect(normalizeRotation(-30)).toBe(-30);
	});

	it('snaps angles to steps', () => {
		expect(snapRotation(22, 15)).toBe(15);
		expect(snapRotation(23, 15)).toBe(30);
		expect(snapRotation(-7, 15)).toBe(0);
		expect(snapRotation(358, 15)).toBe(0);
	});

	it('measures angles clockwise from the positive x axis', () => {
		expect(measureAngle({ x: 0, y: 0 }, { x: 0, y: 10 })).toBe(90);
		expect(measureAngle({ x: 0, y: 0 }, { x: -10, y: 0 })).toBe(180);
	});
});

describe('snapToGrid', () => {
	it('rounds to the nearest grid line', () => {
		expect(snapToGrid(11, 8)).toBe(8);
		expect(snapToGrid(12, 8)).toBe(16);
		expect(snapToGrid(-3, 8)).toBe(-0);
	});
});
