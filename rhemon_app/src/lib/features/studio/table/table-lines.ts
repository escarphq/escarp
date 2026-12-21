// SPDX-License-Identifier: AGPL-3.0-only

import type { PlacedCell } from '#lib/features/documents/tables.ts';
import type { TableCell, TableNode } from '#lib/features/documents/types.ts';
import {
	createEmptyCell,
	LINE_LIMITS,
	readFormat,
	readTableModel,
	writeTableModel,
	type CellFormat,
	type CreateId,
	type TableAxis,
	type TableModel
} from './table-model.ts';

interface AxisFields {
	start: 'row' | 'column';
	span: 'rowspan' | 'colspan';
	header: 'headerRows' | 'headerColumns';
	lines: 'rows' | 'columns';
	cross: TableAxis;
}

const AXES: Readonly<Record<TableAxis, AxisFields>> = {
	row: { start: 'row', span: 'rowspan', header: 'headerRows', lines: 'rows', cross: 'column' },
	column: {
		start: 'column',
		span: 'colspan',
		header: 'headerColumns',
		lines: 'columns',
		cross: 'row'
	}
};

export function countLines(model: TableModel, axis: TableAxis): number {
	return model[AXES[axis].lines].length;
}

function withLines(model: TableModel, axis: TableAxis, lines: readonly object[]): TableModel {
	return { ...model, [AXES[axis].lines]: lines };
}

function mapCellsOnLine(
	cells: readonly PlacedCell<TableCell>[],
	axis: TableAxis,
	line: number
): ReadonlyMap<number, PlacedCell<TableCell>> {
	const { start, span, cross } = AXES[axis];
	const across = AXES[cross];
	const found = new Map<number, PlacedCell<TableCell>>();
	for (const cell of cells) {
		if (cell[start] > line || cell[start] + cell[span] <= line) continue;
		for (let offset = 0; offset < cell[across.span]; offset += 1) {
			found.set(cell[across.start] + offset, cell);
		}
	}
	return found;
}

function inheritFormat(
	before: PlacedCell<TableCell> | undefined,
	after: PlacedCell<TableCell> | undefined
): CellFormat {
	const nearest = before ?? after;
	if (!nearest) return {};
	const { fill, ...format } = readFormat(nearest.cell);
	const agrees = !before || !after || before.cell.fill === after.cell.fill;
	return agrees && fill !== undefined ? { ...format, fill } : format;
}

export function insertLines(
	node: TableNode,
	axis: TableAxis,
	index: number,
	count: number,
	createId: CreateId
): TableNode {
	const model = readTableModel(node);
	const { start, span, header, lines, cross } = AXES[axis];
	const total = countLines(model, axis);
	if (count < 1 || total + count > LINE_LIMITS[axis]) return node;
	const cells = model.cells.map((cell) => {
		if (cell[start] >= index) return { ...cell, [start]: cell[start] + count };
		return cell[start] + cell[span] > index ? { ...cell, [span]: cell[span] + count } : cell;
	});
	const cellsBefore = mapCellsOnLine(model.cells, axis, index - 1);
	const cellsAfter = mapCellsOnLine(model.cells, axis, index);
	const added: PlacedCell<TableCell>[] = [];
	for (let crossLine = 0; crossLine < countLines(model, cross); crossLine += 1) {
		const before = cellsBefore.get(crossLine);
		const after = cellsAfter.get(crossLine);
		if (before && before === after) continue;
		const format = inheritFormat(before, after);
		for (let offset = 0; offset < count; offset += 1) {
			added.push({
				cell: createEmptyCell(createId, format),
				row: axis === 'row' ? index + offset : crossLine,
				column: axis === 'row' ? crossLine : index + offset,
				rowspan: 1,
				colspan: 1
			});
		}
	}
	const next = withLines(
		{
			...model,
			cells: [...cells, ...added],
			[header]: model[header] + (index < model[header] ? count : 0)
		},
		axis,
		model[lines].toSpliced(index, 0, ...Array.from({ length: count }, () => ({})))
	);
	return writeTableModel(node, next, createId);
}

export function deleteLines(
	node: TableNode,
	axis: TableAxis,
	index: number,
	count: number,
	createId: CreateId
): TableNode {
	const model = readTableModel(node);
	const { start, span, header, lines } = AXES[axis];
	if (count < 1 || count >= countLines(model, axis)) return node;
	const end = index + count;
	const countRemovedBefore = (line: number) => Math.min(Math.max(line - index, 0), count);
	const cells = model.cells.flatMap((cell) => {
		const from = cell[start];
		const to = from + cell[span];
		const removed = Math.max(Math.min(to, end) - Math.max(from, index), 0);
		if (removed === cell[span]) return [];
		return [{ ...cell, [start]: from - countRemovedBefore(from), [span]: cell[span] - removed }];
	});
	const next = withLines(
		{ ...model, cells, [header]: model[header] - countRemovedBefore(model[header]) },
		axis,
		model[lines].toSpliced(index, count)
	);
	return writeTableModel(node, next, createId);
}

export function moveLines(
	node: TableNode,
	axis: TableAxis,
	index: number,
	count: number,
	target: number,
	createId: CreateId
): TableNode | undefined {
	const model = readTableModel(node);
	const { start, span, lines } = AXES[axis];
	if (target >= index && target <= index + count) return node;
	const order = Array.from({ length: countLines(model, axis) }, (_, line) => line);
	const moved = order.splice(index, count);
	order.splice(target > index ? target - count : target, 0, ...moved);
	const positions = new Map(order.map((line, position) => [line, position]));
	const cells: PlacedCell<TableCell>[] = [];
	for (const cell of model.cells) {
		const slots = Array.from(
			{ length: cell[span] },
			(_, offset) => positions.get(cell[start] + offset) ?? 0
		);
		const first = Math.min(...slots);
		if (Math.max(...slots) - first + 1 !== cell[span]) return undefined;
		cells.push({ ...cell, [start]: first });
	}
	const source: readonly object[] = model[lines];
	const next = withLines(
		{ ...model, cells },
		axis,
		order.map((line) => source[line])
	);
	return writeTableModel(node, next, createId);
}

export function setHeaderLines(node: TableNode, axis: TableAxis, count: number): TableNode {
	return { ...node, [AXES[axis].header]: count > 0 ? count : undefined };
}

export function resizeTable(
	node: TableNode,
	axis: TableAxis,
	size: number,
	createId: CreateId
): TableNode {
	const total = countLines(readTableModel(node), axis);
	return size > total
		? insertLines(node, axis, total, size - total, createId)
		: deleteLines(node, axis, size, total - size, createId);
}
