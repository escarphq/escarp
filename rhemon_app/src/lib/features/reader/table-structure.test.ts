// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { resolveTableGrid } from '#lib/features/documents/tables.ts';
import { describeTableStructure, findHeaderScope } from './table-structure.ts';

function describeTable(rows: unknown, headers: { headerRows?: number; headerColumns?: number }) {
	const grid = resolveTableGrid({ type: 'table', columns: [{}, {}, {}], rows, ...headers });
	const structure = describeTableStructure(grid);
	return {
		columns: structure.columnGroups.map(({ start, end }) => [start, end]),
		rows: structure.rowGroups.map(({ header, start, end }) => [
			header ? 'head' : 'body',
			start,
			end
		]),
		scopes: Object.fromEntries(
			grid.cells.map((placed): [string, unknown] => [
				String(placed.cell.id),
				findHeaderScope(grid, structure, placed)
			])
		)
	};
}

describe('table structure', () => {
	it('describes grouped headers and their scopes', () => {
		expect(
			describeTable(
				[
					{
						cells: [
							{ id: 'corner', rowspan: 2 },
							{ id: 'group', colspan: 2 }
						]
					},
					{ cells: [{ id: 'left' }, { id: 'right' }] },
					{ cells: [{ id: 'rows', rowspan: 2 }, { id: 'a' }, { id: 'b' }] },
					{ cells: [{ id: 'c' }, { id: 'd' }] },
					{ cells: [{ id: 'row' }, { id: 'e' }, { id: 'f' }] }
				],
				{ headerRows: 2, headerColumns: 1 }
			)
		).toEqual({
			columns: [
				[0, 1],
				[1, 3]
			],
			rows: [
				['head', 0, 2],
				['body', 2, 4],
				['body', 4, 5]
			],
			scopes: {
				corner: 'col',
				group: 'colgroup',
				left: 'col',
				right: 'col',
				rows: 'rowgroup',
				row: 'row'
			}
		});
	});

	it('keeps one body when a cell crosses the header boundary', () => {
		const { rows, scopes } = describeTable(
			[
				{ cells: [{ id: 'a', rowspan: 2 }, { id: 'b' }, { id: 'c' }] },
				{ cells: [{ id: 'd' }, { id: 'e' }] }
			],
			{ headerRows: 1 }
		);
		expect(rows).toEqual([['body', 0, 2]]);
		expect(scopes).toMatchObject({ a: 'col', b: 'col', d: undefined });
	});
});
