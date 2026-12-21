// SPDX-License-Identifier: AGPL-3.0-only

import type { PlotPoint } from './marks.ts';

export type LabelSide = 'above' | 'below';

export interface PointLabel extends PlotPoint {
	series: number;
	category: number;
	side: LabelSide;
}

const LABEL_DISTANCE = 6;
const SIDES: readonly LabelSide[] = ['above', 'below'];

function findCenter(y: number, side: LabelSide): number {
	return side === 'above' ? y - LABEL_DISTANCE : y + LABEL_DISTANCE;
}

function placeCategoryLabels(
	points: readonly Omit<PointLabel, 'side'>[],
	occupied: Map<number, number>
): PointLabel[] {
	return points.flatMap((point) => {
		const side = SIDES.find((candidate) => {
			const center = findCenter(point.y, candidate);
			return [...occupied].every(
				([series, y]) => series === point.series || Math.abs(y - center) >= LABEL_DISTANCE
			);
		});
		if (!side) return [];
		occupied.set(-1 - point.series, findCenter(point.y, side));
		return [{ ...point, side }];
	});
}

export function placePointLabels(rows: readonly (readonly (PlotPoint | null)[])[]): PointLabel[] {
	const count = rows[0]?.length ?? 0;
	return Array.from({ length: count }, (_, category) => {
		const points = rows
			.flatMap((row, series) => {
				const point = row[category];
				return point === null ? [] : [{ series, category, ...point }];
			})
			.sort((a, b) => a.y - b.y);
		return placeCategoryLabels(points, new Map(points.map(({ series, y }) => [series, y])));
	}).flat();
}
