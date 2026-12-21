// SPDX-License-Identifier: AGPL-3.0-only

import { resolveColor } from './colors.ts';
import type { CellAlign, CellVerticalAlign, DocumentNode, TableLineDisplay } from './types.ts';

export const MAX_COLUMN_WEIGHT = 10_000;
export const MAX_TABLE_LINE_WIDTH = 20;
export const DEFAULT_TABLE_LINES: TableLineDisplay = 'rows';

export interface CellArea {
	row: number;
	column: number;
	rowspan: number;
	colspan: number;
}

export interface PlacedCell<Cell = Record<string, unknown>> extends CellArea {
	cell: Cell;
}

export interface TableGrid<Cell = Record<string, unknown>> {
	rowCount: number;
	columnCount: number;
	headerRows: number;
	headerColumns: number;
	cells: readonly PlacedCell<Cell>[];
}

export interface ResolvedTableLines {
	show: TableLineDisplay;
	color: string | undefined;
	width: number | undefined;
}

export const MIN_COLUMN_WEIGHT = 1;
const FULL_SHARE = 100;

const LINE_DISPLAYS: ReadonlySet<unknown> = new Set<TableLineDisplay>([
	'all',
	'rows',
	'outline',
	'none'
]);
const CELL_ALIGNMENTS: ReadonlySet<unknown> = new Set<CellAlign>(['start', 'center', 'end']);
const CELL_VERTICAL_ALIGNMENTS: ReadonlySet<unknown> = new Set<CellVerticalAlign>([
	'top',
	'middle',
	'bottom'
]);

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function listRecords(value: unknown): Record<string, unknown>[] {
	return Array.isArray(value) ? value.filter(isRecord) : [];
}

function resolveCount(value: unknown, min: number, max: number): number {
	return Number.isInteger(value) ? Math.min(Math.max(value as number, min), max) : min;
}

export function resolveTableGrid(node: DocumentNode): TableGrid {
	const rows = listRecords(node.rows).map((row) => listRecords(row.cells));
	const coveredUntil: number[] = [];
	const cells: PlacedCell[] = [];
	let columnCount = listRecords(node.columns).length;
	const isFree = (row: number, column: number) => (coveredUntil[column] ?? 0) <= row;
	rows.forEach((rowCells, row) => {
		let column = 0;
		for (const cell of rowCells) {
			while (!isFree(row, column)) column += 1;
			const wanted = resolveCount(cell.colspan, 1, Math.max(columnCount - column, 1));
			const rowspan = resolveCount(cell.rowspan, 1, rows.length - row);
			let colspan = 1;
			while (colspan < wanted && isFree(row, column + colspan)) colspan += 1;
			coveredUntil.length = Math.max(coveredUntil.length, column + colspan);
			coveredUntil.fill(row + rowspan, column, column + colspan);
			cells.push({ cell, row, column, rowspan, colspan });
			column += colspan;
			columnCount = Math.max(columnCount, column);
		}
	});
	return {
		rowCount: rows.length,
		columnCount,
		headerRows: resolveCount(node.headerRows, 0, rows.length),
		headerColumns: resolveCount(node.headerColumns, 0, columnCount),
		cells
	};
}

function resolveColumnWeight(width: unknown): number | undefined {
	return typeof width === 'number' && width >= MIN_COLUMN_WEIGHT && width <= MAX_COLUMN_WEIGHT
		? width
		: undefined;
}

export function resolveColumnShares(columns: unknown, columnCount: number): number[] {
	const declared = listRecords(columns).map((column) => resolveColumnWeight(column.width));
	const weights = Array.from({ length: columnCount }, (_, index) => declared[index]);
	const known = weights.filter((weight) => weight !== undefined);
	const average =
		known.length === 0 ? 1 : known.reduce((sum, value) => sum + value, 0) / known.length;
	const resolved = weights.map((weight) => weight ?? average);
	const total = resolved.reduce((sum, weight) => sum + weight, 0);
	return resolved.map((weight) => (weight / total) * FULL_SHARE);
}

export function resolveTableLines(lines: unknown): ResolvedTableLines {
	const { show, color, width }: Record<string, unknown> = isRecord(lines) ? lines : {};
	return {
		show: LINE_DISPLAYS.has(show) ? (show as TableLineDisplay) : DEFAULT_TABLE_LINES,
		color: resolveColor(color),
		width:
			typeof width === 'number' && width > 0 && width <= MAX_TABLE_LINE_WIDTH ? width : undefined
	};
}

export function resolveCellAlign(align: unknown): CellAlign | undefined {
	return CELL_ALIGNMENTS.has(align) ? (align as CellAlign) : undefined;
}

export function resolveCellVerticalAlign(valign: unknown): CellVerticalAlign | undefined {
	return CELL_VERTICAL_ALIGNMENTS.has(valign) ? (valign as CellVerticalAlign) : undefined;
}
