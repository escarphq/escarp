// SPDX-License-Identifier: AGPL-3.0-only

import { resolveColor } from './colors.ts';
import { MAX_CHART_CATEGORIES, MAX_CHART_SERIES, MAX_CHART_VALUE } from './limits.ts';
import type { ChartKind, ChartLegend } from './types.ts';

export type ChartValue = number | null;

export interface ResolvedSeries {
	name: string;
	color: string | undefined;
	values: ChartValue[];
}

export interface ResolvedChart {
	kind: ChartKind | undefined;
	title: string;
	description: string;
	categories: string[];
	series: ResolvedSeries[];
	unit: string;
	categoryTitle: string;
	valueTitle: string;
	min: number | undefined;
	max: number | undefined;
	horizontal: boolean;
	stacked: boolean;
	showValues: boolean;
	legend: ChartLegend | undefined;
}

export type ChartDataProblem = 'noData' | 'pieSeries' | 'pieNegative' | 'pieSum';

export type ChartProblem = ChartDataProblem | 'title' | 'seriesName';

export const CHART_KINDS: readonly ChartKind[] = ['bar', 'line', 'area', 'pie'];

export const CHART_LEGENDS: readonly ChartLegend[] = ['top', 'bottom', 'none'];

const AXIS_KINDS: ReadonlySet<ChartKind> = new Set<ChartKind>(['bar', 'line', 'area']);

const STACKABLE_KINDS: ReadonlySet<ChartKind> = new Set<ChartKind>(['bar', 'area']);

export function hasChartAxes(kind: ChartKind | undefined): boolean {
	return kind !== undefined && AXIS_KINDS.has(kind);
}

export function canStackChart(kind: ChartKind | undefined): boolean {
	return kind !== undefined && STACKABLE_KINDS.has(kind);
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function readText(value: unknown): string {
	return typeof value === 'string' ? value : '';
}

export function isChartValue(value: unknown): value is number {
	return typeof value === 'number' && Number.isFinite(value) && Math.abs(value) <= MAX_CHART_VALUE;
}

function readBound(value: unknown): number | undefined {
	return isChartValue(value) ? value : undefined;
}

function readSeries(series: Record<string, unknown>, length: number): ResolvedSeries {
	const values: unknown[] = Array.isArray(series.values) ? series.values : [];
	return {
		name: readText(series.name),
		color: resolveColor(series.color),
		values: Array.from({ length }, (_, index) => {
			const value = values[index];
			return isChartValue(value) ? value : null;
		})
	};
}

export function readChart(node: Readonly<Record<string, unknown>>): ResolvedChart {
	const kind = CHART_KINDS.find((candidate) => candidate === node.chart);
	const categories = Array.isArray(node.categories)
		? node.categories.slice(0, MAX_CHART_CATEGORIES).map(readText)
		: [];
	const series = Array.isArray(node.series)
		? node.series.filter(isRecord).slice(0, MAX_CHART_SERIES)
		: [];
	const xAxis = hasChartAxes(kind) && isRecord(node.xAxis) ? node.xAxis : {};
	const yAxis = hasChartAxes(kind) && isRecord(node.yAxis) ? node.yAxis : {};
	const min = readBound(yAxis.min);
	const max = readBound(yAxis.max);
	const ordered = min === undefined || max === undefined || min < max;
	return {
		kind,
		title: readText(node.title).trim(),
		description: readText(node.description).trim(),
		categories,
		series: series.map((entry) => readSeries(entry, categories.length)),
		unit: readText(node.unit).trim(),
		categoryTitle: readText(xAxis.title).trim(),
		valueTitle: readText(yAxis.title).trim(),
		min: ordered ? min : undefined,
		max: ordered ? max : undefined,
		horizontal: kind === 'bar' && node.horizontal === true,
		stacked: canStackChart(kind) && node.stacked === true,
		showValues: node.values === true,
		legend: CHART_LEGENDS.find((candidate) => candidate === node.legend)
	};
}

export function listChartNumbers(series: readonly ResolvedSeries[]): number[] {
	return series.flatMap(({ values }) => values.filter((value) => value !== null));
}

export function findChartDataProblem(chart: ResolvedChart): ChartDataProblem | undefined {
	const numbers = listChartNumbers(chart.series);
	if (numbers.length === 0) return 'noData';
	if (chart.kind !== 'pie') return undefined;
	if (chart.series.length !== 1) return 'pieSeries';
	if (numbers.some((value) => value < 0)) return 'pieNegative';
	return numbers.every((value) => value === 0) ? 'pieSum' : undefined;
}

export function listChartProblems(chart: ResolvedChart): ChartProblem[] {
	const problems: ChartProblem[] = [];
	if (chart.title === '') problems.push('title');
	const dataProblem = findChartDataProblem(chart);
	if (dataProblem) problems.push(dataProblem);
	const unnamed = chart.series.some(({ name }) => name.trim() === '');
	if (chart.series.length > 1 && unnamed) problems.push('seriesName');
	return problems;
}
