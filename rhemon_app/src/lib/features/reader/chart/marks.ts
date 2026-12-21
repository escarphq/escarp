// SPDX-License-Identifier: AGPL-3.0-only

import type { Extent, Extents } from './stacking.ts';
import type { ValueScale } from './value-scale.ts';

export type BarDirection = 'up' | 'down' | 'left' | 'right';

export interface Bar {
	series: number;
	category: number;
	x: number;
	y: number;
	width: number;
	height: number;
	direction: BarDirection;
	outermost: boolean;
	raised: boolean;
}

export interface BarOptions {
	horizontal: boolean;
	stacked: boolean;
}

export interface PlotPoint {
	x: number;
	y: number;
}

const FULL = 100;
const GROUP_SHARE = 0.72;
const BAR_SHARE = 0.92;
const MAX_COLUMN_THICKNESS = 8;
const MAX_ROW_THICKNESS = 16;
const COORDINATE_DECIMALS = 3;

function round(value: number): number {
	return Number(value.toFixed(COORDINATE_DECIMALS)) + 0;
}

function clampShare(share: number): number {
	return Math.min(Math.max(share, 0), 1);
}

export function locateCategory(index: number, count: number): number {
	return round(((index + 0.5) / count) * FULL);
}

export function locateValue(scale: ValueScale, value: number): number {
	return round((1 - scale.locate(value)) * FULL);
}

function findDirection(extent: Extent, horizontal: boolean): BarDirection {
	const negative = extent.end < extent.start;
	if (horizontal) return negative ? 'left' : 'right';
	return negative ? 'down' : 'up';
}

export function layoutBars(extents: Extents, scale: ValueScale, options: BarOptions): Bar[] {
	const { horizontal, stacked } = options;
	const count = extents[0]?.length ?? 0;
	const lanes = stacked ? 1 : extents.length;
	const lane = Math.min(
		(FULL / count) * (GROUP_SHARE / lanes),
		horizontal ? MAX_ROW_THICKNESS : MAX_COLUMN_THICKNESS
	);
	const thickness = round(lane * (lanes > 1 ? BAR_SHARE : 1));
	return extents.flatMap((row, series) =>
		row.flatMap((extent, category): Bar[] => {
			if (extent === null) return [];
			const position = stacked ? 0 : series;
			const center = ((category + 0.5) / count) * FULL + (position - (lanes - 1) / 2) * lane;
			const across = round(center - thickness / 2);
			const from = clampShare(scale.locate(extent.start));
			const to = clampShare(scale.locate(extent.end));
			const along = round((horizontal ? Math.min(from, to) : 1 - Math.max(from, to)) * FULL);
			const length = round(Math.abs(to - from) * FULL);
			return [
				{
					series,
					category,
					x: horizontal ? along : across,
					y: horizontal ? across : along,
					width: horizontal ? length : thickness,
					height: horizontal ? thickness : length,
					direction: findDirection(extent, horizontal),
					outermost: extent.outermost,
					raised: extent.start !== 0
				}
			];
		})
	);
}

export function locatePoints(
	row: readonly (Extent | null)[],
	scale: ValueScale,
	edge: 'start' | 'end'
): (PlotPoint | null)[] {
	return row.map((extent, category) =>
		extent === null
			? null
			: { x: locateCategory(category, row.length), y: locateValue(scale, extent[edge]) }
	);
}

function splitAtGaps(points: readonly (PlotPoint | null)[]): number[][] {
	const segments: number[][] = [];
	let current: number[] | undefined;
	for (const [index, point] of points.entries()) {
		if (point === null) {
			current = undefined;
			continue;
		}
		if (current) current.push(index);
		else segments.push((current = [index]));
	}
	return segments;
}

function connect(points: readonly (PlotPoint | null)[], indexes: readonly number[]): string {
	return indexes
		.flatMap((index) => {
			const point = points[index];
			return point === null ? [] : [`${point.x} ${point.y}`];
		})
		.join('L');
}

export function formatLinePath(points: readonly (PlotPoint | null)[]): string {
	return splitAtGaps(points)
		.map((indexes) => `M${connect(points, indexes)}`)
		.join('');
}

export function formatAreaPath(
	upper: readonly (PlotPoint | null)[],
	lower: readonly (PlotPoint | null)[]
): string {
	return splitAtGaps(upper)
		.map((indexes) => `M${connect(upper, indexes)}L${connect(lower, indexes.toReversed())}Z`)
		.join('');
}

export function listIsolatedPoints(points: readonly (PlotPoint | null)[]): ReadonlySet<number> {
	return new Set(splitAtGaps(points).flatMap((indexes) => (indexes.length === 1 ? indexes : [])));
}
