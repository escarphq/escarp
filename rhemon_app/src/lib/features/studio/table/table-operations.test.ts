// SPDX-License-Identifier: AGPL-3.0-only

import { beforeEach, describe, expect, it } from 'vitest';
import type { Inline, TableCell, TableNode } from '#lib/features/documents/types.ts';
import {
	clearCells,
	findMergeBlocker,
	formatCells,
	mergeCells,
	pasteCells,
	splitCells,
	type PastedTable
} from './table-cells.ts';
import { deleteLines, insertLines, moveLines, resizeTable, setHeaderLines } from './table-lines.ts';
import { readCellGrid } from './table-model.ts';
import { describeTableChange } from './table-operations.ts';
import {
	distributeColumns,
	moveColumnBorder,
	readColumnShares,
	setColumnShare
} from './table-widths.ts';

let nextId = 0;
const createId = () => `new-${(nextId += 1)}`;

beforeEach(() => {
	nextId = 0;
});

function text(value: string): Inline[] {
	return value === '' ? [] : [{ type: 'text', text: value }];
}

function cell(value: string, fields: Partial<TableCell> = {}): TableCell {
	return { id: value, content: text(value), ...fields };
}

function table(rows: readonly (readonly TableCell[])[], columns: number): TableNode {
	return {
		type: 'table',
		columns: Array.from({ length: columns }, () => ({})),
		rows: rows.map((cells) => ({ cells: [...cells] }))
	};
}

function letters(): TableNode {
	return table(
		[
			[cell('a'), cell('b'), cell('c')],
			[cell('d'), cell('e'), cell('f')],
			[cell('g'), cell('h'), cell('i')]
		],
		3
	);
}

function readText(content: readonly Inline[]): string {
	return content.map((inline) => (inline.type === 'text' ? inline.text : '*')).join('');
}

function draw(node: TableNode): string[] {
	const grid = readCellGrid(node);
	const slots = Array.from({ length: node.rows.length }, () =>
		Array.from({ length: node.columns.length }, () => '')
	);
	for (const placed of grid.cells) {
		for (let row = placed.row; row < placed.row + placed.rowspan; row += 1) {
			for (let column = placed.column; column < placed.column + placed.colspan; column += 1) {
				expect(slots[row][column]).toBe('');
				slots[row][column] = readText(placed.cell.content) || '.';
			}
		}
	}
	expect(slots.flat()).not.toContain('');
	const ids = grid.cells.map((placed) => placed.cell.id);
	expect(new Set(ids).size).toBe(ids.length);
	expect(grid.cells.every((placed) => (placed.cell.colspan ?? 1) === placed.colspan)).toBe(true);
	expect(grid.cells.every((placed) => (placed.cell.rowspan ?? 1) === placed.rowspan)).toBe(true);
	return slots.map((row) => row.join('|'));
}

describe('table lines', () => {
	it('inserts empty rows and columns and grows spans that cross them', () => {
		const merged = mergeCells(letters(), { row: 0, column: 0, rowspan: 2, colspan: 2 }, createId);
		expect(draw(merged)).toEqual(['a b d e|a b d e|c', 'a b d e|a b d e|f', 'g|h|i']);
		expect(draw(insertLines(merged, 'row', 1, 1, createId))).toEqual([
			'a b d e|a b d e|c',
			'a b d e|a b d e|.',
			'a b d e|a b d e|f',
			'g|h|i'
		]);
		expect(draw(insertLines(merged, 'column', 0, 2, createId))).toEqual([
			'.|.|a b d e|a b d e|c',
			'.|.|a b d e|a b d e|f',
			'.|.|g|h|i'
		]);
		expect(draw(insertLines(merged, 'column', 3, 1, createId))[2]).toBe('g|h|i|.');
	});

	it('continues the format of the neighbours', () => {
		const node = table(
			[
				[cell('a', { fill: '#112233', align: 'end' }), cell('b')],
				[cell('c', { fill: '#112233' }), cell('d', { fill: '#445566' })]
			],
			2
		);
		const [, inserted] = insertLines(node, 'row', 1, 1, createId).rows;
		expect(inserted.cells[0]).toMatchObject({ content: [], fill: '#112233', align: 'end' });
		expect(inserted.cells[1]).not.toHaveProperty('fill');
	});

	it('deletes rows and columns, shrinks spans and keeps at least one', () => {
		const merged = mergeCells(letters(), { row: 0, column: 0, rowspan: 2, colspan: 2 }, createId);
		expect(draw(deleteLines(merged, 'row', 0, 1, createId))).toEqual([
			'a b d e|a b d e|f',
			'g|h|i'
		]);
		expect(draw(deleteLines(merged, 'column', 1, 2, createId))).toEqual([
			'a b d e',
			'a b d e',
			'g'
		]);
		expect(deleteLines(merged, 'row', 0, 3, createId)).toBe(merged);
	});

	it('keeps headers with the lines they belong to', () => {
		const node = setHeaderLines(letters(), 'row', 1);
		expect(insertLines(node, 'row', 0, 1, createId).headerRows).toBe(2);
		expect(insertLines(node, 'row', 1, 1, createId).headerRows).toBe(1);
		expect(deleteLines(node, 'row', 0, 1, createId).headerRows).toBeUndefined();
		expect(setHeaderLines(node, 'row', 0).headerRows).toBeUndefined();
	});

	it('moves lines with their fields unless that would tear a merged cell', () => {
		const node = letters();
		node.columns[0] = { width: 3, note: 'kept' };
		const moved = moveLines(node, 'column', 0, 1, 3, createId);
		expect(moved && draw(moved)).toEqual(['b|c|a', 'e|f|d', 'h|i|g']);
		expect(moved?.columns[2]).toEqual({ width: 3, note: 'kept' });
		const merged = mergeCells(letters(), { row: 0, column: 0, rowspan: 2, colspan: 1 }, createId);
		expect(moveLines(merged, 'row', 0, 1, 3, createId)).toBeUndefined();
		const block = moveLines(merged, 'row', 0, 2, 3, createId);
		expect(block && draw(block)).toEqual(['g|h|i', 'a d|b|c', 'a d|e|f']);
	});

	it('resizes a table at its end', () => {
		expect(draw(resizeTable(letters(), 'row', 4, createId))).toHaveLength(4);
		expect(draw(resizeTable(letters(), 'column', 1, createId))).toEqual(['a', 'd', 'g']);
		expect(resizeTable(letters(), 'column', 101, createId).columns).toHaveLength(3);
	});
});

describe('table cells', () => {
	it('merges whole cells, joins their contents and keeps the first cell', () => {
		const node = letters();
		node.rows[0].cells[1].content = [{ type: 'text', text: 'b', marks: [{ type: 'strong' }] }];
		const merged = mergeCells(node, { row: 0, column: 0, rowspan: 1, colspan: 3 }, createId);
		expect(merged.rows[0].cells).toEqual([
			{
				id: 'a',
				colspan: 3,
				content: [
					{ type: 'text', text: 'a ' },
					{ type: 'text', text: 'b', marks: [{ type: 'strong' }] },
					{ type: 'text', text: ' c' }
				]
			}
		]);
		const wider = mergeCells(merged, { row: 0, column: 0, rowspan: 2, colspan: 1 }, createId);
		expect(draw(wider)[1]).toBe('a b c d e f|a b c d e f|a b c d e f');
	});

	it('refuses to merge one cell or to move a redaction marker', () => {
		const node = letters();
		expect(findMergeBlocker(node, { row: 0, column: 0, rowspan: 1, colspan: 1 })).toBe('single');
		node.rows[0].cells[1].content = [{ type: 'redaction' }];
		const area = { row: 0, column: 0, rowspan: 1, colspan: 2 };
		expect(findMergeBlocker(node, area)).toBe('redaction');
		expect(mergeCells(node, area, createId)).toBe(node);
	});

	it('splits merged cells into cells of the same format', () => {
		const node = formatCells(letters(), new Set(['a']), { fill: '#112233' });
		const area = { row: 0, column: 0, rowspan: 2, colspan: 2 };
		const split = splitCells(mergeCells(node, area, createId), area, createId);
		expect(draw(split)).toEqual(['a b d e|.|c', '.|.|f', 'g|h|i']);
		expect(split.rows[1].cells[1].fill).toBe('#112233');
	});

	it('formats and clears cells without losing unknown fields', () => {
		const node = letters();
		node.rows[0].cells[0] = { ...node.rows[0].cells[0], align: 'end', note: 'kept' };
		const formatted = formatCells(node, new Set(['a']), { align: undefined, fill: '#112233' });
		expect(formatted.rows[0].cells[0]).toEqual({
			id: 'a',
			content: text('a'),
			note: 'kept',
			fill: '#112233'
		});
		expect(formatted.rows[1]).toBe(node.rows[1]);
		expect(clearCells(node, new Set(['a'])).rows[0].cells[0]).toMatchObject({
			content: [],
			note: 'kept'
		});
	});

	it('pastes a grid over cells, splits what it cuts and grows the table', () => {
		const pasted: PastedTable = {
			rowCount: 2,
			columnCount: 2,
			cells: [
				{ row: 0, column: 0, rowspan: 1, colspan: 2, content: text('X'), align: 'center' },
				{ row: 1, column: 0, rowspan: 1, colspan: 1, content: text('Y') },
				{ row: 1, column: 1, rowspan: 1, colspan: 1, content: [] }
			]
		};
		const merged = mergeCells(letters(), { row: 1, column: 1, rowspan: 2, colspan: 2 }, createId);
		const target = { row: 2, column: 2, rowspan: 1, colspan: 1 };
		const result = pasteCells(merged, target, pasted, createId);
		expect(result && draw(result)).toEqual(['a|b|c|.', 'd|e f h i|.|.', 'g|.|X|X', '.|.|Y|.']);
		expect(pasteCells(merged, { ...target, column: 99 }, pasted, createId)).toBeUndefined();
	});

	it('repeats a single pasted cell with fresh citation ids', () => {
		const content: Inline[] = [{ type: 'citation', id: 'cited', sources: ['source'] }];
		const pasted: PastedTable = {
			rowCount: 1,
			columnCount: 1,
			cells: [{ row: 0, column: 0, rowspan: 1, colspan: 1, content }]
		};
		const target = { row: 0, column: 0, rowspan: 1, colspan: 2 };
		const result = pasteCells(letters(), target, pasted, createId);
		const ids = result?.rows[0].cells.flatMap((entry) => entry.content.map((inline) => inline.id));
		expect(ids).toEqual(['new-1', 'new-2', undefined]);
	});

	it('stays a complete grid through many mixed changes', () => {
		let seed = 7;
		const pick = (limit: number) => {
			seed = (seed * 48_271) % 2_147_483_647;
			return seed % limit;
		};
		let node = letters();
		for (let step = 0; step < 400; step += 1) {
			const rows = node.rows.length;
			const columns = node.columns.length;
			const axis = pick(2) === 0 ? 'row' : 'column';
			const total = axis === 'row' ? rows : columns;
			const row = pick(rows);
			const column = pick(columns);
			const area = {
				row,
				column,
				rowspan: 1 + pick(Math.min(rows - row, 2)),
				colspan: 1 + pick(Math.min(columns - column, 2))
			};
			const changes = [
				() => (total < 9 ? insertLines(node, axis, pick(total + 1), 1 + pick(2), createId) : node),
				() => deleteLines(node, axis, pick(total), 1, createId),
				() => moveLines(node, axis, pick(total), 1, pick(total + 1), createId) ?? node,
				() => mergeCells(node, area, createId),
				() => splitCells(node, area, createId)
			];
			node = changes[pick(changes.length)]();
			draw(node);
		}
	});
});

describe('column widths', () => {
	it('moves a border between two columns and keeps the others', () => {
		const shares = readColumnShares(moveColumnBorder(letters(), 1, 10));
		expect(shares[0]).toBeCloseTo(43.33, 1);
		expect(shares[1]).toBeCloseTo(23.33, 1);
		expect(shares[2]).toBeCloseTo(33.33, 1);
		expect(readColumnShares(moveColumnBorder(letters(), 1, 90))[1]).toBeCloseTo(1, 1);
	});

	it('sets one share and scales the others', () => {
		const shares = readColumnShares(setColumnShare(letters(), 0, 50));
		expect(shares.map(Math.round)).toEqual([50, 25, 25]);
		expect(readColumnShares(setColumnShare(letters(), 0, 100))[1]).toBeCloseTo(1, 1);
	});

	it('distributes all columns by removing their widths', () => {
		const uneven = moveColumnBorder(letters(), 1, 10);
		expect(distributeColumns(uneven, 0, 3).columns).toEqual([{}, {}, {}]);
		const shares = readColumnShares(distributeColumns(uneven, 0, 2));
		expect(shares[0]).toBeCloseTo(shares[1], 1);
	});
});

describe('table changes', () => {
	it('writes only the fields that changed', () => {
		const node = letters();
		expect(describeTableChange('table', node, setHeaderLines(node, 'row', 1))).toEqual([
			{ type: 'setNodeField', nodeId: 'table', field: 'headerRows', value: 1 }
		]);
		expect(describeTableChange('table', node, { ...node, rows: [...node.rows] })).toEqual([]);
	});
});
