// SPDX-License-Identifier: AGPL-3.0-only

import { isChartValue, type ChartValue } from '#lib/features/documents/charts.ts';
import {
	MAX_CHART_CATEGORIES,
	MAX_CHART_LABEL_LENGTH,
	MAX_CHART_SERIES
} from '#lib/features/documents/limits.ts';
import { collapseControlCharacters } from '#lib/features/documents/plain-text.ts';
import type { ChartSeries, DocumentNode } from '#lib/features/documents/types.ts';

const CUT_SURROGATE = /[\uD800-\uDBFF]$/u;

export interface ChartData {
	readonly categories: readonly string[];
	readonly series: readonly ChartSeries[];
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function fitValues(values: unknown, length: number): ChartValue[] {
	const known: unknown[] = Array.isArray(values) ? values : [];
	return Array.from({ length }, (_, row) => {
		const value = known[row];
		return isChartValue(value) ? value : null;
	});
}

export function readChartData(node: DocumentNode): ChartData {
	const categories = Array.isArray(node.categories)
		? node.categories.map((category: unknown) => (typeof category === 'string' ? category : ''))
		: [];
	const series = Array.isArray(node.series) ? node.series.filter(isRecord) : [];
	return {
		categories,
		series: series.map((entry) => ({
			...entry,
			name: typeof entry.name === 'string' ? entry.name : '',
			values: fitValues(entry.values, categories.length)
		}))
	};
}

export function cleanChartLabel(text: string): string {
	const shortened = collapseControlCharacters(text).trim().slice(0, MAX_CHART_LABEL_LENGTH);
	return shortened.replace(CUT_SURROGATE, '').trimEnd();
}

export function hasChartNumbers({ series }: ChartData): boolean {
	return series.some(({ values }) => values.some((value) => value !== null));
}

export function isChartDataEmpty(data: ChartData): boolean {
	return (
		!hasChartNumbers(data) &&
		data.categories.every((category) => category === '') &&
		data.series.every(({ name }) => name === '')
	);
}

export function extendChartData(data: ChartData, rows: number, columns: number): ChartData {
	const length = Math.min(Math.max(rows, data.categories.length), MAX_CHART_CATEGORIES);
	const width = Math.min(Math.max(columns, data.series.length), MAX_CHART_SERIES);
	const categories = Array.from({ length }, (_, row) => data.categories[row] ?? '');
	const series = Array.from({ length: width }, (_, column): ChartSeries => {
		const existing = data.series[column] ?? { name: '', values: [] };
		return { ...existing, values: fitValues(existing.values, length) };
	});
	return { categories, series };
}

export function setCategory(data: ChartData, row: number, text: string): ChartData {
	const extended = extendChartData(data, row + 1, 1);
	return { ...extended, categories: extended.categories.with(row, cleanChartLabel(text)) };
}

function changeSeries(
	data: ChartData,
	column: number,
	change: (series: ChartSeries) => ChartSeries
): ChartData {
	return { ...data, series: data.series.with(column, change(data.series[column])) };
}

export function setSeriesName(data: ChartData, column: number, text: string): ChartData {
	return changeSeries(extendChartData(data, 0, column + 1), column, (series) => ({
		...series,
		name: cleanChartLabel(text)
	}));
}

export function setValue(
	data: ChartData,
	row: number,
	column: number,
	value: ChartValue
): ChartData {
	return changeSeries(extendChartData(data, row + 1, column + 1), column, (series) => ({
		...series,
		values: series.values.with(row, value)
	}));
}

export function insertCategory(data: ChartData, row: number): ChartData {
	return {
		categories: data.categories.toSpliced(row, 0, ''),
		series: data.series.map((series) => ({
			...series,
			values: series.values.toSpliced(row, 0, null)
		}))
	};
}

export function removeCategory(data: ChartData, row: number): ChartData {
	return {
		categories: data.categories.toSpliced(row, 1),
		series: data.series.map((series) => ({ ...series, values: series.values.toSpliced(row, 1) }))
	};
}

function moveEntry<Entry>(entries: readonly Entry[], from: number, to: number): Entry[] {
	return entries.toSpliced(from, 1).toSpliced(to, 0, entries[from]);
}

export function moveCategory(data: ChartData, from: number, to: number): ChartData {
	return {
		categories: moveEntry(data.categories, from, to),
		series: data.series.map((series) => ({
			...series,
			values: moveEntry(series.values, from, to)
		}))
	};
}

export function insertSeries(data: ChartData, column: number): ChartData {
	const added = { name: '', values: fitValues([], data.categories.length) };
	return { ...data, series: data.series.toSpliced(column, 0, added) };
}

export function removeSeries(data: ChartData, column: number): ChartData {
	return { ...data, series: data.series.toSpliced(column, 1) };
}

export function moveSeries(data: ChartData, from: number, to: number): ChartData {
	return { ...data, series: moveEntry(data.series, from, to) };
}
