// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { resolveColumnShares, resolveTableGrid, resolveTableLines } from './tables.ts';

function describeCells(rows: unknown, columns: unknown = [{}, {}, {}]) {
	const grid = resolveTableGrid({ type: 'table', columns, rows });
	return grid.cells.map(
		({ cell, row, column, rowspan, colspan }) =>
			`${String(cell.id)}@${row},${column}:${rowspan}x${colspan}`
	);
}

describe('table grid', () => {
	it('places cells around spans from earlier rows', () => {
		expect(
			describeCells([
				{
					cells: [
						{ id: 'a', rowspan: 2 },
						{ id: 'b', colspan: 2 }
					]
				},
				{ cells: [{ id: 'c' }, { id: 'd' }] },
				{ cells: [{ id: 'e', colspan: 3 }] }
			])
		).toEqual(['a@0,0:2x1', 'b@0,1:1x2', 'c@1,1:1x1', 'd@1,2:1x1', 'e@2,0:1x3']);
	});

	it('limits spans that leave the table or overlap', () => {
		expect(
			describeCells([
				{ cells: [{ id: 'a' }, { id: 'b', rowspan: 9 }, { id: 'c' }] },
				{
					cells: [
						{ id: 'd', colspan: 3 },
						{ id: 'e', colspan: 7 }
					]
				}
			])
		).toEqual(['a@0,0:1x1', 'b@0,1:2x1', 'c@0,2:1x1', 'd@1,0:1x1', 'e@1,2:1x1']);
	});

	it('tolerates malformed tables', () => {
		const grid = resolveTableGrid({
			type: 'table',
			columns: 'none',
			rows: [null, { cells: [{ id: 'a', colspan: 0, rowspan: 1.5 }, 'b'] }, { cells: 4 }],
			headerRows: 99,
			headerColumns: -2
		});
		expect(grid).toMatchObject({ rowCount: 2, columnCount: 1, headerRows: 2, headerColumns: 0 });
		expect(grid.cells).toHaveLength(1);
	});
});

describe('column shares', () => {
	it('uses the average weight for columns without one', () => {
		expect(resolveColumnShares([{ width: 1 }, { width: 3 }, {}], 3)).toEqual([
			expect.closeTo(16.67, 1),
			50,
			expect.closeTo(33.33, 1)
		]);
	});

	it('ignores weights outside the allowed range', () => {
		expect(resolveColumnShares([{ width: 0 }, { width: 20_000 }], 2)).toEqual([50, 50]);
		expect(resolveColumnShares(undefined, 4)).toEqual([25, 25, 25, 25]);
	});
});

describe('table lines', () => {
	it('keeps valid values and replaces the others by defaults', () => {
		expect(resolveTableLines(undefined)).toEqual({ show: 'rows' });
		expect(resolveTableLines({ show: 'all', color: '#112233', width: 2 })).toEqual({
			show: 'all',
			color: '#112233',
			width: 2
		});
		expect(resolveTableLines({ show: 'dotted', color: 'red', width: 21 })).toEqual({
			show: 'rows'
		});
	});
});
