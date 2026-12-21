// SPDX-License-Identifier: AGPL-3.0-only

import { MAX_TABLE_COLUMNS, MAX_TABLE_ROWS } from '#lib/features/documents/limits.ts';
import {
	resolveTableGrid,
	type CellArea,
	type PlacedCell,
	type TableGrid
} from '#lib/features/documents/tables.ts';
import type {
	DocumentNode,
	TableCell,
	TableColumn,
	TableNode,
	TableRow
} from '#lib/features/documents/types.ts';

export type TableAxis = 'row' | 'column';

export type CreateId = () => string;

export type CellFormat = Pick<TableCell, 'align' | 'valign' | 'fill'>;

type RowFields = Omit<TableRow, 'cells'>;

export interface TableModel {
	columns: readonly TableColumn[];
	rows: readonly RowFields[];
	headerRows: number;
	headerColumns: number;
	cells: readonly PlacedCell<TableCell>[];
}

export const LINE_LIMITS: Readonly<Record<TableAxis, number>> = {
	row: MAX_TABLE_ROWS,
	column: MAX_TABLE_COLUMNS
};

export function isTableNode(node: DocumentNode | undefined): node is TableNode {
	return node?.type === 'table' && Array.isArray(node.columns) && Array.isArray(node.rows);
}

export function findTableCell(node: TableNode, id: string): TableCell | undefined {
	for (const { cells } of node.rows) {
		const cell = cells.find((entry) => entry.id === id);
		if (cell) return cell;
	}
	return undefined;
}

export function readCellGrid(node: TableNode): TableGrid<TableCell> {
	return resolveTableGrid(node) as TableGrid<TableCell>;
}

export function readTableModel(node: TableNode): TableModel {
	const grid = readCellGrid(node);
	return {
		columns: Array.from({ length: grid.columnCount }, (_, index) => node.columns[index] ?? {}),
		rows: node.rows.map((row) => omitFields(row, ['cells'])),
		headerRows: grid.headerRows,
		headerColumns: grid.headerColumns,
		cells: grid.cells
	};
}

export function omitFields<Value extends object, Field extends string>(
	value: Value,
	fields: readonly Field[]
): Omit<Value, Field> {
	const kept = Object.entries(value).filter(
		([field]) => !(fields as readonly string[]).includes(field)
	);
	return Object.fromEntries(kept) as Omit<Value, Field>;
}

export function readFormat({ align, valign, fill }: TableCell): CellFormat {
	return {
		...(align === undefined ? {} : { align }),
		...(valign === undefined ? {} : { valign }),
		...(fill === undefined ? {} : { fill })
	};
}

export function createEmptyCell(createId: CreateId, format: CellFormat = {}): TableCell {
	return { id: createId(), content: [], ...format };
}

function areasIntersect(first: CellArea, second: CellArea): boolean {
	return (
		first.row < second.row + second.rowspan &&
		second.row < first.row + first.rowspan &&
		first.column < second.column + second.colspan &&
		second.column < first.column + first.colspan
	);
}

export function uniteAreas(first: CellArea, second: CellArea): CellArea {
	const row = Math.min(first.row, second.row);
	const column = Math.min(first.column, second.column);
	return {
		row,
		column,
		rowspan: Math.max(first.row + first.rowspan, second.row + second.rowspan) - row,
		colspan: Math.max(first.column + first.colspan, second.column + second.colspan) - column
	};
}

export function coverSpans(cells: readonly CellArea[], area: CellArea): CellArea {
	let covered = area;
	for (;;) {
		const next = cells
			.filter((cell) => areasIntersect(cell, covered))
			.reduce((united, cell) => uniteAreas(united, cell), covered);
		if (next.rowspan === covered.rowspan && next.colspan === covered.colspan) return covered;
		covered = next;
	}
}

export function listCellsIn<Cell extends CellArea>(cells: readonly Cell[], area: CellArea): Cell[] {
	return cells.filter((cell) => areasIntersect(cell, area));
}

function withSpans({ cell, rowspan, colspan }: PlacedCell<TableCell>): TableCell {
	if ((cell.rowspan ?? 1) === rowspan && (cell.colspan ?? 1) === colspan) return cell;
	return {
		...omitFields(cell, ['rowspan', 'colspan']),
		...(colspan > 1 ? { colspan } : {}),
		...(rowspan > 1 ? { rowspan } : {})
	} as TableCell;
}

function fillGaps(model: TableModel, createId: CreateId): PlacedCell<TableCell>[] {
	const columnCount = model.columns.length;
	const covered = new Set<number>();
	for (const { row, column, rowspan, colspan } of model.cells) {
		for (let line = row; line < row + rowspan; line += 1) {
			for (let slot = column; slot < column + colspan; slot += 1) {
				covered.add(line * columnCount + slot);
			}
		}
	}
	return model.rows.flatMap((_, row) =>
		model.columns.flatMap((__, column) =>
			covered.has(row * columnCount + column)
				? []
				: [{ cell: createEmptyCell(createId), row, column, rowspan: 1, colspan: 1 }]
		)
	);
}

export function writeTableModel(node: TableNode, model: TableModel, createId: CreateId): TableNode {
	const cells = [...model.cells, ...fillGaps(model, createId)].sort((a, b) => a.column - b.column);
	const rows: TableRow[] = model.rows.map((row) => ({ ...row, cells: [] }));
	for (const placed of cells) rows[placed.row].cells.push(withSpans(placed));
	return {
		...node,
		columns: [...model.columns],
		rows,
		headerRows: model.headerRows || undefined,
		headerColumns: model.headerColumns || undefined
	};
}
