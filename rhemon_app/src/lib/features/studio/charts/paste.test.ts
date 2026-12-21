// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ChartData } from './chart-data.ts';
import type { DecimalSeparator } from './number-input.ts';
import { CATEGORY_COLUMN, HEADER_ROW, pasteTable, type CellPosition } from './paste.ts';
import { readTextTable } from './tabular-text.ts';

const EMPTY: ChartData = { categories: [], series: [] };
const FILLED: ChartData = {
	categories: ['a', 'b'],
	series: [{ name: 'One', color: '#112233', values: [1, 2] }]
};
const START: CellPosition = { row: 0, column: CATEGORY_COLUMN };

function paste(text: string, data = EMPTY, position = START, fallback: DecimalSeparator = '.') {
	return pasteTable(data, readTextTable(text), position, fallback);
}

function summarize({ categories, series }: ChartData) {
	return { categories, series: series.map(({ name, values }) => [name, ...values]) };
}

describe('readTextTable', () => {
	it('reads quoted cells with separators, quotes and line breaks', () => {
		expect(readTextTable('\uFEFFName;Note\r\n"A;B";"say ""hi""\nthere"\r\n')).toEqual([
			['Name', 'Note'],
			['A;B', 'say "hi"\nthere']
		]);
	});

	it('takes a column of decimal commas for numbers instead of two columns', () => {
		expect(readTextTable('1,5\n2,75')).toEqual([['1,5'], ['2,75']]);
		expect(readTextTable('Year,Value\n2010,5')).toEqual([
			['Year', 'Value'],
			['2010', '5']
		]);
	});
});

describe('pasting into an empty chart', () => {
	it('recognizes names, categories and decimal commas from a spreadsheet', () => {
		const { data, values, unreadable } = paste('Jahr\tNord\tSüd\n2019\t1,5\t1.200\n2020\t\t0\n');

		expect(summarize(data)).toEqual({
			categories: ['2019', '2020'],
			series: [
				['Nord', 1.5, null],
				['Süd', 1200, 0]
			]
		});
		expect([values, unreadable]).toEqual([3, 0]);
	});

	it('takes a row of years for series names', () => {
		expect(summarize(paste('Stadt\t2019\t2020\nBerlin\t1\t2').data)).toEqual({
			categories: ['Berlin'],
			series: [
				['2019', 1],
				['2020', 2]
			]
		});
	});

	it('keeps the first row as data when nothing marks it as a header', () => {
		expect(summarize(paste('Berlin\t3.7\nHamburg\t1.9').data)).toEqual({
			categories: ['Berlin', 'Hamburg'],
			series: [['', 3.7, 1.9]]
		});
	});
});

describe('pasting into existing data', () => {
	it('fills from the chosen cell, extends rows and keeps everything else', () => {
		const { data } = paste('5\n6', FILLED, { row: 1, column: 0 });

		expect(data).toEqual({
			categories: ['a', 'b', ''],
			series: [{ name: 'One', color: '#112233', values: [1, 5, 6] }]
		});
	});

	it('adds series to the right, with names when pasted into the header', () => {
		const { data } = paste('Two\tThree\n7\t8\n9\tx', FILLED, { row: HEADER_ROW, column: 1 });

		expect(summarize(data).series).toEqual([
			['One', 1, 2],
			['Two', 7, 9],
			['Three', 8, null]
		]);
	});

	it('leaves cells empty that are not numbers and reports them', () => {
		const result = paste('n/a\nabout 5', FILLED, { row: 0, column: 0 });

		expect(result.data.series[0].values).toEqual([null, null]);
		expect(result.unreadable).toBe(1);
	});

	it('cuts what exceeds the limits and says so', () => {
		const rows = Array.from({ length: 510 }, (_, index) => `c${index}\t${index}`).join('\n');
		const wide = Array.from({ length: 23 }, (_, index) => index).join('\t');

		expect(paste(rows)).toMatchObject({ cutRows: 10, cutSeries: 0 });
		expect(paste(rows).data.categories).toHaveLength(500);
		expect(paste(wide, FILLED, { row: 0, column: 0 })).toMatchObject({ cutSeries: 3 });
	});
});
