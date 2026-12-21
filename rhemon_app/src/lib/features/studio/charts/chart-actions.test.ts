// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import type { ArticleDocument, ChartKind, DocumentNode } from '#lib/features/documents/types.ts';
import { DocumentStore } from '../core/document-store.svelte.ts';
import {
	changeChart,
	changeChartData,
	mergeAxis,
	setSeriesColor,
	switchChartKind
} from './chart-actions.ts';
import { readChartData } from './chart-data.ts';

const CHART: DocumentNode = {
	type: 'chart',
	chart: 'bar',
	title: 'Rainfall',
	categories: ['a', 'b'],
	series: [{ name: 'One', values: [1, -2], later: true }],
	xAxis: { title: 'Year' },
	yAxis: { title: 'Rain', min: 0, later: 1 },
	horizontal: true,
	stacked: true
};

function createStore() {
	const document: ArticleDocument = {
		schema: 1,
		root: 'article',
		nodes: {
			article: { type: 'article', children: ['title', 'chart'] },
			title: { type: 'heading', content: [] },
			chart: CHART
		},
		sources: {}
	};
	return new DocumentStore(document);
}

function switchTo(store: DocumentStore, kind: ChartKind) {
	switchChartKind(store, { id: 'chart', node: store.document.nodes.chart }, kind);
}

describe('switchChartKind', () => {
	it('removes only settings the new type forbids and restores them on the way back', () => {
		const store = createStore();

		switchTo(store, 'pie');
		const settings = new Set(['xAxis', 'yAxis', 'horizontal', 'stacked']);
		const rest = Object.fromEntries(
			Object.entries(CHART).filter(([field]) => !settings.has(field))
		);
		expect(store.document.nodes.chart).toEqual({ ...rest, chart: 'pie' });

		switchTo(store, 'line');
		expect(store.document.nodes.chart).toEqual({
			...rest,
			chart: 'line',
			xAxis: CHART.xAxis,
			yAxis: CHART.yAxis
		});

		switchTo(store, 'bar');
		expect(store.document.nodes.chart).toEqual(CHART);
	});

	it('is one undo step', () => {
		const store = createStore();

		switchTo(store, 'pie');
		store.undo();

		expect(store.document.nodes.chart).toEqual(CHART);
		expect(store.changed).toBe(false);
	});
});

describe('chart transactions', () => {
	const target = { id: 'chart', node: CHART };

	it('changes nothing when the data stayed the same', () => {
		expect(changeChartData(target, '', readChartData(CHART)).operations).toEqual([]);
		expect(changeChart(target, '', { title: 'Rainfall', unit: undefined }).operations).toEqual([]);
	});

	it('removes empty axis settings and keeps the ones it does not know', () => {
		expect(mergeAxis(CHART, 'yAxis', { title: undefined, min: undefined })).toEqual({ later: 1 });
		expect(mergeAxis(CHART, 'xAxis', { title: undefined })).toBeUndefined();
	});

	it('sets and resets the color of a series without touching its data', () => {
		const store = createStore();
		store.commit(setSeriesColor(target, readChartData(CHART), 0, '#112233'));
		const colored = store.document.nodes.chart;
		expect(colored.series).toEqual([
			{ name: 'One', values: [1, -2], later: true, color: '#112233' }
		]);

		store.commit(
			setSeriesColor({ id: 'chart', node: colored }, readChartData(colored), 0, undefined)
		);
		expect(store.document.nodes.chart.series).toEqual(CHART.series);
	});
});
