// SPDX-License-Identifier: AGPL-3.0-only

import { remintElementIds } from '#lib/features/documents/element-ids.ts';
import type { CellArea, PlacedCell } from '#lib/features/documents/tables.ts';
import type { Inline, Mark, TableCell, TableNode } from '#lib/features/documents/types.ts';
import type { SimpleMarkName } from '../text/schema.ts';
import { insertLines } from './table-lines.ts';
import {
	coverSpans,
	createEmptyCell,
	LINE_LIMITS,
	listCellsIn,
	omitFields,
	readFormat,
	readTableModel,
	writeTableModel,
	type CellFormat,
	type CreateId
} from './table-model.ts';

export interface PastedCell extends CellArea {
	content: Inline[];
	align?: TableCell['align'];
}

export interface PastedTable {
	rowCount: number;
	columnCount: number;
	cells: readonly PastedCell[];
}

type MergeBlocker = 'single' | 'redaction';

function isPlainText(
	inline: Inline | undefined
): inline is Inline & { type: 'text'; text: string } {
	return (
		inline?.type === 'text' &&
		Object.keys(inline).every((field) => field === 'type' || field === 'text')
	);
}

function joinContents(contents: readonly (readonly Inline[])[]): Inline[] {
	const joined: Inline[] = [];
	const append = (inline: Inline) => {
		const last = joined.at(-1);
		if (isPlainText(last) && isPlainText(inline)) {
			joined[joined.length - 1] = { type: 'text', text: last.text + inline.text };
		} else {
			joined.push(inline);
		}
	};
	for (const content of contents) {
		if (content.length === 0) continue;
		if (joined.length > 0) append({ type: 'text', text: ' ' });
		content.forEach(append);
	}
	return joined;
}

export function findMergeBlocker(node: TableNode, area: CellArea): MergeBlocker | undefined {
	const { cells } = readTableModel(node);
	const [, ...others] = listCellsIn(cells, coverSpans(cells, area));
	if (others.length === 0) return 'single';
	return others.some(({ cell }) => cell.content.some(({ type }) => type === 'redaction'))
		? 'redaction'
		: undefined;
}

export function mergeCells(node: TableNode, area: CellArea, createId: CreateId): TableNode {
	if (findMergeBlocker(node, area)) return node;
	const model = readTableModel(node);
	const covered = coverSpans(model.cells, area);
	const merged = listCellsIn(model.cells, covered);
	const cell = {
		...merged[0].cell,
		content: joinContents(merged.map((entry) => entry.cell.content))
	};
	const kept = model.cells.filter((entry) => !merged.includes(entry));
	return writeTableModel(node, { ...model, cells: [...kept, { ...covered, cell }] }, createId);
}

function splitPlaced(
	{ cell, row, column, rowspan, colspan }: PlacedCell<TableCell>,
	createId: CreateId
): PlacedCell<TableCell>[] {
	const format = readFormat(cell);
	return Array.from({ length: rowspan * colspan }, (_, index) => ({
		cell: index === 0 ? cell : createEmptyCell(createId, format),
		row: row + Math.floor(index / colspan),
		column: column + (index % colspan),
		rowspan: 1,
		colspan: 1
	}));
}

export function hasMergedCells(node: TableNode, area: CellArea): boolean {
	return listCellsIn(readTableModel(node).cells, area).some(
		({ rowspan, colspan }) => rowspan > 1 || colspan > 1
	);
}

export function splitCells(node: TableNode, area: CellArea, createId: CreateId): TableNode {
	const model = readTableModel(node);
	const merged = new Set(listCellsIn(model.cells, area));
	const cells = model.cells.flatMap((entry) =>
		merged.has(entry) ? splitPlaced(entry, createId) : [entry]
	);
	return writeTableModel(node, { ...model, cells }, createId);
}

function changeCells(
	node: TableNode,
	ids: Iterable<string>,
	change: (cell: TableCell) => TableCell
): TableNode {
	const changed = new Set(ids);
	const rows = node.rows.map((row) =>
		row.cells.some(({ id }) => changed.has(id))
			? { ...row, cells: row.cells.map((cell) => (changed.has(cell.id) ? change(cell) : cell)) }
			: row
	);
	return { ...node, rows };
}

export function formatCells(
	node: TableNode,
	ids: Iterable<string>,
	format: Partial<Record<keyof CellFormat, string | undefined>>
): TableNode {
	const removed = Object.entries(format).flatMap(([field, value]) =>
		value === undefined ? [field] : []
	);
	return changeCells(node, ids, (cell) => omitFields({ ...cell, ...format }, removed) as TableCell);
}

export function setCellFills(
	node: TableNode,
	fills: ReadonlyMap<string, string | undefined>
): TableNode {
	return changeCells(node, fills.keys(), (cell) => {
		const fill = fills.get(cell.id);
		return fill === undefined ? (omitFields(cell, ['fill']) as TableCell) : { ...cell, fill };
	});
}

export function replaceCellContent(node: TableNode, id: string, content: Inline[]): TableNode {
	return changeCells(node, [id], (cell) => ({ ...cell, content }));
}

export function clearCells(node: TableNode, ids: Iterable<string>): TableNode {
	return changeCells(node, ids, (cell) =>
		cell.content.length === 0 ? cell : { ...cell, content: [] }
	);
}

function hasMark(inline: Inline, mark: SimpleMarkName): boolean {
	return Array.isArray(inline.marks) && (inline.marks as Mark[]).some(({ type }) => type === mark);
}

function changeMark(inline: Inline, mark: SimpleMarkName, wanted: boolean): Inline {
	if (inline.type !== 'text' || hasMark(inline, mark) === wanted) return inline;
	const others = ((inline.marks ?? []) as Mark[]).filter(({ type }) => type !== mark);
	const marks = wanted ? [...others, { type: mark }] : others;
	return (marks.length > 0 ? { ...inline, marks } : omitFields(inline, ['marks'])) as Inline;
}

export function toggleCellMark(
	node: TableNode,
	ids: Iterable<string>,
	mark: SimpleMarkName
): TableNode {
	const selected = new Set(ids);
	const texts = node.rows
		.flatMap((row) => row.cells.filter(({ id }) => selected.has(id)))
		.flatMap((cell) => cell.content.filter(({ type }) => type === 'text'));
	const wanted = !texts.every((inline) => hasMark(inline, mark));
	return changeCells(node, selected, (cell) => ({
		...cell,
		content: cell.content.map((inline) => changeMark(inline, mark, wanted))
	}));
}

function copyContent(content: Inline[], createId: CreateId): Inline[] {
	return remintElementIds({ type: 'heading', content }, createId).content as Inline[];
}

function fillCells(
	node: TableNode,
	area: CellArea,
	{ content }: PastedCell,
	createId: CreateId
): TableNode {
	const ids = listCellsIn(readTableModel(node).cells, area).map(({ cell }) => cell.id);
	return changeCells(node, ids, (cell) => ({ ...cell, content: copyContent(content, createId) }));
}

function coversOneCell({ rowCount, columnCount }: PastedTable): boolean {
	return rowCount === 1 && columnCount === 1;
}

export function measurePasteArea(target: CellArea, pasted: PastedTable): CellArea {
	return coversOneCell(pasted)
		? target
		: {
				row: target.row,
				column: target.column,
				rowspan: pasted.rowCount,
				colspan: pasted.columnCount
			};
}

export function pasteCells(
	node: TableNode,
	target: CellArea,
	pasted: PastedTable,
	createId: CreateId
): TableNode | undefined {
	if (coversOneCell(pasted)) return fillCells(node, target, pasted.cells[0], createId);
	const area = measurePasteArea(target, pasted);
	const { rows, columns } = readTableModel(node);
	const rowsNeeded = area.row + area.rowspan;
	const columnsNeeded = area.column + area.colspan;
	if (rowsNeeded > LINE_LIMITS.row || columnsNeeded > LINE_LIMITS.column) return undefined;
	const taller = insertLines(node, 'row', rows.length, rowsNeeded - rows.length, createId);
	const wider = insertLines(
		taller,
		'column',
		columns.length,
		columnsNeeded - columns.length,
		createId
	);
	const model = readTableModel(splitCells(wider, area, createId));
	const replaced = listCellsIn(model.cells, area);
	const added = pasted.cells.map(({ content, align, ...position }) => {
		const row = area.row + position.row;
		const column = area.column + position.column;
		const original = replaced.find((entry) => entry.row === row && entry.column === column);
		const cell = original?.cell ?? createEmptyCell(createId);
		return {
			...position,
			row,
			column,
			cell: { ...cell, content, ...(align === undefined ? {} : { align }) }
		};
	});
	const kept = model.cells.filter((entry) => !replaced.includes(entry));
	return writeTableModel(wider, { ...model, cells: [...kept, ...added] }, createId);
}
