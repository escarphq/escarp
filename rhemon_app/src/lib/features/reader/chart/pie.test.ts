// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { formatSlicePath, layoutSlices, placeSliceLabels } from './pie.ts';

describe('layoutSlices', () => {
	it('divides the full turn by share and skips missing values', () => {
		const slices = layoutSlices([1, null, 3]);

		expect(slices.map(({ category, share }) => [category, share])).toEqual([
			[0, 0.25],
			[2, 0.75]
		]);
		expect(slices[0].end).toBeCloseTo(Math.PI / 2);
		expect(slices[1].end).toBeCloseTo(2 * Math.PI);
	});

	it('does not overflow with the largest values', () => {
		expect(layoutSlices([1e15, 1e15]).map(({ share }) => share)).toEqual([0.5, 0.5]);
	});
});

describe('formatSlicePath', () => {
	it('draws a single category as a full circle without a radius line', () => {
		const [only] = layoutSlices([5]);

		expect(formatSlicePath(only)).not.toContain('L');
		expect(formatSlicePath(layoutSlices([5, 5])[0])).toContain('M50 50L');
	});
});

describe('placeSliceLabels', () => {
	it('keeps labels of many small slices apart', () => {
		const labels = placeSliceLabels(layoutSlices([100, 1, 1, 1, 1]));
		const left = labels.filter(({ side }) => side === 'left').map(({ position }) => position);
		const gaps = left.toSorted((a, b) => a - b).map((y, index, all) => y - (all[index - 1] ?? -99));

		expect(left.length).toBeGreaterThan(3);
		expect(Math.min(...gaps)).toBeGreaterThanOrEqual(8.9);
	});
});
