// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { createValueScale, findNiceStep } from './value-scale.ts';

describe('createValueScale', () => {
	it('starts bars at zero and ends on a round tick', () => {
		const scale = createValueScale([12, 87], { includeZero: true });

		expect(scale.ticks).toEqual([0, 20, 40, 60, 80, 100]);
		expect(scale.locate(50)).toBe(0.5);
	});

	it('covers negative and positive values with a tick at zero', () => {
		expect(createValueScale([-4, 5], { includeZero: true }).ticks).toEqual([-4, -2, 0, 2, 4, 6]);
	});

	it('zooms in on lines that stay far away from zero', () => {
		expect(createValueScale([1012, 1019], { includeZero: false }).min).toBeGreaterThan(1000);
		expect(createValueScale([2, 19], { includeZero: false }).min).toBe(0);
	});

	it('keeps tick values free of rounding errors', () => {
		expect(createValueScale([0.1, 0.3], { includeZero: true }).ticks).toEqual([0, 0.1, 0.2, 0.3]);
	});

	it('uses the given range and keeps ticks inside it', () => {
		const scale = createValueScale([0, 10], { includeZero: true, min: 1, max: 9 });

		expect([scale.min, scale.max]).toEqual([1, 9]);
		expect(scale.ticks).toEqual([2, 4, 6, 8]);
	});

	it.each([[[0]], [[7, 7]], [[-3]], [[1e15, -1e15]], [[1e-12]]])(
		'has a usable range for %j',
		(values) => {
			const scale = createValueScale(values, { includeZero: true });

			expect(scale.max).toBeGreaterThan(scale.min);
			expect(scale.ticks.length).toBeGreaterThan(1);
			expect(scale.ticks.length).toBeLessThan(12);
			for (const value of values) expect(scale.locate(value)).toBeGreaterThanOrEqual(0);
		}
	);

	it('handles a bound beyond every value', () => {
		const scale = createValueScale([1, 5], { includeZero: true, min: 10 });

		expect(scale.min).toBe(10);
		expect(scale.max).toBeGreaterThan(10);
	});
});

describe('findNiceStep', () => {
	it('chooses 1, 2, 2.5 or 5 times a power of ten', () => {
		expect([4, 9, 12, 24, 48, 0.5].map(findNiceStep)).toEqual([1, 2, 2.5, 5, 10, 0.1]);
	});
});
