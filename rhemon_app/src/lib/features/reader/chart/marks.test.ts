// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ResolvedSeries } from '#lib/features/documents/charts.ts';
import {
	formatAreaPath,
	formatLinePath,
	layoutBars,
	listIsolatedPoints,
	locatePoints
} from './marks.ts';
import { layoutExtents, stackSeries } from './stacking.ts';
import { createValueScale } from './value-scale.ts';

function series(...rows: (number | null)[][]): ResolvedSeries[] {
	return rows.map((values) => ({ name: '', color: undefined, values }));
}

describe('stackSeries', () => {
	it('stacks positive and negative values away from zero', () => {
		const [first, second, third] = stackSeries(series([3], [-2], [4]));

		expect(first[0]).toMatchObject({ start: 0, end: 3, outermost: false });
		expect(second[0]).toMatchObject({ start: 0, end: -2, outermost: true });
		expect(third[0]).toMatchObject({ start: 3, end: 7, outermost: true });
	});

	it('keeps gaps and closes the stack above them', () => {
		const [first, second] = stackSeries(series([null, 1], [2, 2]));

		expect(first[0]).toBeNull();
		expect(second[0]).toMatchObject({ start: 0, end: 2 });
	});
});

describe('layoutBars', () => {
	it('grows bars from zero in both directions without overlapping', () => {
		const scale = createValueScale([4, -4], { includeZero: true });
		const [up, down] = layoutBars(layoutExtents(series([4], [-4]), false), scale, {
			horizontal: false,
			stacked: false
		});

		expect(up).toMatchObject({ direction: 'up', y: 0, height: 50 });
		expect(down).toMatchObject({ direction: 'down', y: 50, height: 50 });
		expect(up.x + up.width).toBeLessThanOrEqual(down.x);
	});

	it('swaps the axes for horizontal bars and clips them to the range', () => {
		const scale = createValueScale([20], { includeZero: true, min: 0, max: 10 });
		const [bar] = layoutBars(layoutExtents(series([20]), false), scale, {
			horizontal: true,
			stacked: false
		});

		expect(bar).toMatchObject({ direction: 'right', x: 0, width: 100 });
	});

	it('draws no bar for a missing value', () => {
		const scale = createValueScale([1], { includeZero: true });
		const bars = layoutBars(layoutExtents(series([null, 1]), false), scale, {
			horizontal: false,
			stacked: false
		});

		expect(bars.map(({ category }) => category)).toEqual([1]);
	});
});

describe('line and area paths', () => {
	const scale = createValueScale([0, 10], { includeZero: true });

	it('interrupts lines at gaps and marks points without a neighbor', () => {
		const [row] = layoutExtents(series([0, 10, null, 10]), false);
		const points = locatePoints(row, scale, 'end');

		expect(formatLinePath(points)).toBe('M12.5 100L37.5 0M87.5 0');
		expect([...listIsolatedPoints(points)]).toEqual([3]);
	});

	it('closes areas along their lower edge', () => {
		const [row] = layoutExtents(series([10, 10]), false);
		const path = formatAreaPath(locatePoints(row, scale, 'end'), locatePoints(row, scale, 'start'));

		expect(path).toBe('M25 0L75 0L75 100L25 100Z');
	});
});
