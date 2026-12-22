// SPDX-License-Identifier: AGPL-3.0-only

import { withColumnGrid, type ResolvedColumnGrid } from '#lib/features/documents/layout.ts';
import { setNodeField, type Operation } from '#lib/features/documents/operations.ts';
import type { ArticleDocument, Breakpoint, NodeId } from '#lib/features/documents/types.ts';
import type { Rect } from './geometry.ts';
import type { SnapLines } from './snapping.ts';

export interface ColumnBand {
	start: number;
	end: number;
}

const SUGGESTED_GRIDS: readonly { minWidth: number; grid: ResolvedColumnGrid }[] = [
	{ minWidth: 960, grid: { count: 12, gutter: 24, margin: 48 } },
	{ minWidth: 480, grid: { count: 6, gutter: 16, margin: 24 } },
	{ minWidth: 160, grid: { count: 4, gutter: 12, margin: 12 } }
];

const SINGLE_COLUMN: ResolvedColumnGrid = { count: 1, gutter: 0, margin: 0 };

export function suggestColumnGrid(width: number): ResolvedColumnGrid {
	return SUGGESTED_GRIDS.find(({ minWidth }) => width >= minWidth)?.grid ?? SINGLE_COLUMN;
}

export function listColumns(grid: ResolvedColumnGrid, width: number): ColumnBand[] {
	const available = width - 2 * grid.margin - (grid.count - 1) * grid.gutter;
	if (available <= 0) return [];
	const columnWidth = available / grid.count;
	return Array.from({ length: grid.count }, (_, index) => {
		const start = grid.margin + index * (columnWidth + grid.gutter);
		return { start, end: start + columnWidth };
	});
}

export function collectColumnLines(columns: readonly ColumnBand[], canvas: Rect): SnapLines {
	const span = { start: canvas.y, end: canvas.y + canvas.height };
	return {
		x: columns.flatMap(({ start, end }) => [
			{ position: canvas.x + start, ...span },
			{ position: canvas.x + end, ...span }
		]),
		y: []
	};
}

export function changeColumnGrid(
	document: ArticleDocument,
	containerId: NodeId,
	breakpoint: Breakpoint,
	grid: ResolvedColumnGrid | undefined
): Operation[] {
	const container = document.nodes[containerId];
	if (!container) return [];
	const layouts = withColumnGrid(container, breakpoint, grid);
	return layouts ? [setNodeField(containerId, 'layouts', layouts)] : [];
}
