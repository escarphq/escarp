// SPDX-License-Identifier: AGPL-3.0-only

import type { CellArea } from '#lib/features/documents/tables.ts';
import type { NodeId } from '#lib/features/documents/types.ts';
import { NODE_ID_ATTRIBUTE } from '../canvas/measure.ts';
import { rotatePoint, toDegrees, type Point, type Rect } from '../canvas/geometry.ts';
import type { TableAxis } from './table-model.ts';

export interface Slot {
	row: number;
	column: number;
}

export interface TableGeometry {
	origin: Point;
	rotation: number;
	scale: number;
	width: number;
	height: number;
	rows: readonly number[];
	columns: readonly number[];
}

const FULL_SHARE = 100;

function readLinearTransform(element: Element): DOMMatrix {
	let combined = new DOMMatrix();
	for (let current: Element | null = element; current; current = current.parentElement) {
		const { rotate, transform } = getComputedStyle(current);
		const own = new DOMMatrix(transform);
		const turned = rotate === 'none' ? own : new DOMMatrix(`rotate(${rotate})`).multiply(own);
		combined = turned.multiply(combined);
	}
	return combined;
}

function offsetBelow(row: HTMLElement, table: HTMLElement, region: HTMLElement): number {
	return table.offsetTop - region.offsetTop + row.offsetTop;
}

export function measureTable(
	region: HTMLElement,
	container: HTMLElement,
	shares: readonly number[]
): TableGeometry | undefined {
	const table = region.querySelector('table');
	if (!table || table.rows.length === 0) return undefined;
	const { a, b } = readLinearTransform(region);
	const scale = Math.hypot(a, b);
	const rotation = toDegrees(Math.atan2(b, a));
	const bounds = region.getBoundingClientRect();
	const outer = container.getBoundingClientRect();
	const width = region.offsetWidth * scale;
	const height = region.offsetHeight * scale;
	const corner = rotatePoint({ x: -width / 2, y: -height / 2 }, rotation);
	const rows = [...table.rows];
	const upright = rotation === 0;
	const readTop = (row: HTMLElement) =>
		upright
			? row.getBoundingClientRect().top - bounds.top
			: offsetBelow(row, table, region) * scale;
	const readBottom = (row: HTMLElement) =>
		upright
			? row.getBoundingClientRect().bottom - bounds.top
			: (offsetBelow(row, table, region) + row.offsetHeight) * scale;
	const tableWidth = upright ? table.getBoundingClientRect().width : table.offsetWidth * scale;
	const start = upright
		? table.getBoundingClientRect().left - bounds.left
		: (table.offsetLeft - region.offsetLeft - region.scrollLeft) * scale;
	const rightToLeft = getComputedStyle(table).direction === 'rtl';
	let share = 0;
	const columns = [0, ...shares.map((value) => (share += value))].map((edge) => {
		const position = rightToLeft ? FULL_SHARE - edge : edge;
		return start + (position / FULL_SHARE) * tableWidth;
	});
	return {
		origin: {
			x: bounds.left + bounds.width / 2 - outer.left + corner.x,
			y: bounds.top + bounds.height / 2 - outer.top + corner.y
		},
		rotation,
		scale,
		width,
		height,
		rows: [...rows.map(readTop), readBottom(rows[rows.length - 1])],
		columns
	};
}

export function toLocalPoint({ origin, rotation }: TableGeometry, point: Point): Point {
	return rotatePoint({ x: point.x - origin.x, y: point.y - origin.y }, -rotation);
}

export function edgesOf(geometry: TableGeometry, axis: TableAxis): readonly number[] {
	return axis === 'row' ? geometry.rows : geometry.columns;
}

function findLine(edges: readonly number[], position: number): number {
	const descending = edges[edges.length - 1] < edges[0];
	const passed = edges
		.slice(1, -1)
		.filter((edge) => (descending ? position < edge : position >= edge));
	return passed.length;
}

export function findSlot(geometry: TableGeometry, local: Point): Slot {
	return {
		row: findLine(geometry.rows, local.y),
		column: findLine(geometry.columns, local.x)
	};
}

export function findNearestEdge(edges: readonly number[], position: number): number {
	return edges.reduce(
		(best, edge, index) =>
			Math.abs(edge - position) < Math.abs(edges[best] - position) ? index : best,
		0
	);
}

export function measureArea({ rows, columns }: TableGeometry, area: CellArea): Rect {
	const start = columns[area.column] ?? 0;
	const end = columns[area.column + area.colspan] ?? start;
	const top = rows[area.row] ?? 0;
	const bottom = rows[area.row + area.rowspan] ?? top;
	return {
		x: Math.min(start, end),
		y: top,
		width: Math.abs(end - start),
		height: bottom - top
	};
}

export function findTableRegion(container: Element, nodeId: NodeId): HTMLElement | undefined {
	const frame = container.querySelector(`[${NODE_ID_ATTRIBUTE}="${CSS.escape(nodeId)}"]`);
	return frame?.querySelector('table')?.parentElement ?? undefined;
}

export function findCellElement(region: Element, cellId: string): HTMLElement | undefined {
	return region.querySelector<HTMLElement>(`[data-cell-id="${CSS.escape(cellId)}"]`) ?? undefined;
}
