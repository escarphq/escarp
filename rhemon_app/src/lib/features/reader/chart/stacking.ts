// SPDX-License-Identifier: AGPL-3.0-only

import type { ChartValue, ResolvedSeries } from '#lib/features/documents/charts.ts';

export interface Extent {
	start: number;
	end: number;
	outermost: boolean;
}

export type Extents = readonly (readonly (Extent | null)[])[];

function toExtent(value: ChartValue): Extent | null {
	return value === null ? null : { start: 0, end: value, outermost: true };
}

export function stackSeries(series: readonly ResolvedSeries[]): Extents {
	const count = series[0]?.values.length ?? 0;
	const extents = series.map(({ values }) => values.map(toExtent));
	for (let category = 0; category < count; category += 1) {
		let above: Extent = { start: 0, end: 0, outermost: true };
		let below = above;
		for (const row of extents) {
			const extent = row[category];
			if (extent === null || extent.end === 0) continue;
			const positive = extent.end > 0;
			const previous = positive ? above : below;
			previous.outermost = false;
			extent.start = previous.end;
			extent.end += previous.end;
			if (positive) above = extent;
			else below = extent;
		}
	}
	return extents;
}

export function layoutExtents(series: readonly ResolvedSeries[], stacked: boolean): Extents {
	return stacked ? stackSeries(series) : series.map(({ values }) => values.map(toExtent));
}
