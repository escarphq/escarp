// SPDX-License-Identifier: AGPL-3.0-only

import type { PlacedCell, TableGrid } from '#lib/features/documents/tables.ts';

export type HeaderScope = 'col' | 'row' | 'colgroup' | 'rowgroup';

export interface LineGroup {
	start: number;
	end: number;
}

export interface TableRowGroup extends LineGroup {
	header: boolean;
	rows: readonly (readonly PlacedCell[])[];
}

export interface TableStructure {
	columnGroups: readonly LineGroup[];
	rowGroups: readonly TableRowGroup[];
}

function splitLines(
	start: number,
	end: number,
	spans: readonly LineGroup[],
	canSplitAt: (line: number) => boolean
): LineGroup[] {
	const boundaries = new Set([start, end]);
	for (const span of spans) {
		if (!canSplitAt(span.start) || !canSplitAt(span.end)) continue;
		boundaries.add(span.start);
		boundaries.add(span.end);
	}
	const sorted = [...boundaries].sort((a, b) => a - b);
	return sorted.slice(1).map((boundary, index) => ({ start: sorted[index], end: boundary }));
}

function listUncrossedRows({ rowCount, cells }: TableGrid): (row: number) => boolean {
	const crossed = new Set<number>();
	for (const { row, rowspan } of cells) {
		for (let line = row + 1; line < row + rowspan; line += 1) crossed.add(line);
	}
	return (row) => row === 0 || row === rowCount || !crossed.has(row);
}

function groupCellsByRow({ rowCount, cells }: TableGrid): PlacedCell[][] {
	const rows: PlacedCell[][] = Array.from({ length: rowCount }, () => []);
	for (const placed of cells) rows[placed.row].push(placed);
	return rows;
}

export function describeTableStructure(grid: TableGrid): TableStructure {
	const { rowCount, columnCount, headerRows, headerColumns, cells } = grid;
	const canSplitAt = listUncrossedRows(grid);
	const rows = groupCellsByRow(grid);
	const separateHeader = headerRows > 0 && headerRows < rowCount && canSplitAt(headerRows);
	const bodyStart = separateHeader ? headerRows : 0;
	const columnSpans =
		headerRows === 0
			? []
			: cells
					.filter(({ row, colspan }) => row === 0 && colspan > 1)
					.map(({ column, colspan }) => ({ start: column, end: column + colspan }));
	const rowSpans =
		headerColumns === 0
			? []
			: cells
					.filter(({ row, column, rowspan }) => row >= headerRows && column === 0 && rowspan > 1)
					.map(({ row, rowspan }) => ({ start: row, end: row + rowspan }));
	const bodyGroups = rowCount === 0 ? [] : splitLines(bodyStart, rowCount, rowSpans, canSplitAt);
	const lineGroups = [
		...(separateHeader ? [{ start: 0, end: headerRows, header: true }] : []),
		...bodyGroups.map((group) => ({ ...group, header: false }))
	];
	return {
		columnGroups: columnCount === 0 ? [] : splitLines(0, columnCount, columnSpans, () => true),
		rowGroups: lineGroups.map((group) => ({ ...group, rows: rows.slice(group.start, group.end) }))
	};
}

function hasGroup(groups: readonly LineGroup[], start: number, span: number): boolean {
	return span > 1 && groups.some((group) => group.start === start && group.end === start + span);
}

export function findHeaderScope(
	grid: TableGrid,
	structure: TableStructure,
	{ row, column, rowspan, colspan }: PlacedCell
): HeaderScope | undefined {
	if (row < grid.headerRows) {
		return hasGroup(structure.columnGroups, column, colspan) ? 'colgroup' : 'col';
	}
	if (column < grid.headerColumns) {
		return hasGroup(structure.rowGroups, row, rowspan) ? 'rowgroup' : 'row';
	}
	return undefined;
}
