// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import {
	insertCategory,
	insertSeries,
	moveCategory,
	moveSeries,
	readChartData,
	removeCategory,
	setCategory,
	setValue,
	type ChartData
} from './chart-data.ts';

const DATA: ChartData = {
	categories: ['a', 'b', 'c'],
	series: [
		{ name: 'One', values: [1, 2, 3], note: 'kept' },
		{ name: 'Two', values: [4, null, 6] }
	]
};

describe('chart data', () => {
	it('moves, inserts and removes rows together with their values', () => {
		expect(moveCategory(DATA, 0, 2)).toEqual({
			categories: ['b', 'c', 'a'],
			series: [
				{ name: 'One', values: [2, 3, 1], note: 'kept' },
				{ name: 'Two', values: [null, 6, 4] }
			]
		});
		expect(insertCategory(DATA, 1).series[0].values).toEqual([1, null, 2, 3]);
		expect(removeCategory(DATA, 1).series[1].values).toEqual([4, 6]);
	});

	it('creates missing rows and the first series when a cell beyond the end is filled', () => {
		expect(setValue({ categories: [], series: [] }, 0, 0, 5)).toEqual({
			categories: [''],
			series: [{ name: '', values: [5] }]
		});
		expect(setCategory(DATA, 3, ' d\n').series[1].values).toEqual([4, null, 6, null]);
		expect(setCategory(DATA, 3, ' d\n').categories.at(-1)).toBe('d');
	});

	it('shortens long names without cutting a character in half', () => {
		const name = setCategory(DATA, 0, `${'a'.repeat(199)}🌍`).categories[0];

		expect(name).toBe('a'.repeat(199));
	});

	it('reorders series and gives new ones empty values', () => {
		expect(moveSeries(DATA, 1, 0).series.map(({ name }) => name)).toEqual(['Two', 'One']);
		expect(insertSeries(DATA, 1).series[1]).toEqual({ name: '', values: [null, null, null] });
	});

	it('keeps unknown fields of a series when reading a document', () => {
		const node = {
			type: 'chart',
			categories: ['a'],
			series: [{ name: 'x', values: [], later: 1 }]
		};

		expect(readChartData(node).series).toEqual([{ name: 'x', values: [null], later: 1 }]);
	});
});
