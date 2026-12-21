// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { findChartDataProblem, listChartProblems, readChart } from './charts.ts';

function chart(fields: Record<string, unknown>) {
	return readChart({
		type: 'chart',
		chart: 'bar',
		title: 'Rainfall',
		categories: ['2020', '2021'],
		series: [{ name: 'Rain', values: [1, 2] }],
		...fields
	});
}

describe('readChart', () => {
	it('replaces values it cannot draw with gaps and fits rows to the categories', () => {
		const { series } = chart({
			categories: ['a', 'b', 'c', 'd'],
			series: [{ name: 'x', values: [1, '2', Number.POSITIVE_INFINITY] }, 'broken']
		});

		expect(series).toEqual([{ name: 'x', color: undefined, values: [1, null, null, null] }]);
	});

	it('ignores settings the chart type does not support', () => {
		const settings = { horizontal: true, stacked: true, yAxis: { title: 'mm', min: 0, max: 5 } };

		expect(chart({ ...settings, chart: 'line' })).toMatchObject({
			horizontal: false,
			stacked: false,
			max: 5
		});
		expect(chart({ ...settings, chart: 'pie' })).toMatchObject({
			stacked: false,
			valueTitle: '',
			max: undefined
		});
	});

	it('drops a reversed value range and unknown choices', () => {
		expect(chart({ yAxis: { min: 5, max: 1 }, legend: 'left', chart: 'radar' })).toMatchObject({
			kind: undefined,
			legend: undefined,
			min: undefined,
			max: undefined
		});
		expect(chart({ yAxis: { min: 5, max: 1 } })).toMatchObject({ min: undefined, max: undefined });
	});
});

describe('chart problems', () => {
	it('accepts zero as data but not only gaps', () => {
		expect(findChartDataProblem(chart({ series: [{ name: '', values: [0, null] }] }))).toBe(
			undefined
		);
		expect(findChartDataProblem(chart({ series: [{ name: '', values: [null, null] }] }))).toBe(
			'noData'
		);
	});

	it('explains why a pie cannot be drawn', () => {
		const pie = (...values: number[][]) =>
			findChartDataProblem(
				chart({ chart: 'pie', series: values.map((row) => ({ name: 'x', values: row })) })
			);

		expect(pie([1, 2], [3, 4])).toBe('pieSeries');
		expect(pie([1, -2])).toBe('pieNegative');
		expect(pie([0, 0])).toBe('pieSum');
		expect(pie([0, 2])).toBeUndefined();
	});

	it('requires names only when several series have to be told apart', () => {
		const unnamed = { name: ' ', values: [1, 2] };

		expect(listChartProblems(chart({ series: [unnamed] }))).toEqual([]);
		expect(listChartProblems(chart({ title: ' ', series: [unnamed, unnamed] }))).toEqual([
			'title',
			'seriesName'
		]);
	});
});
