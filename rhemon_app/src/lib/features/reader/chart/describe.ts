// SPDX-License-Identifier: AGPL-3.0-only

import {
	listChartNumbers,
	type ChartDataProblem,
	type ResolvedChart
} from '#lib/features/documents/charts.ts';
import type { ChartKind } from '#lib/features/documents/types.ts';
import { m } from '#lib/paraglide/messages.js';
import { appendUnit, type NumberFormatter } from './numbers.ts';

const KIND_NAMES: Readonly<Record<ChartKind, () => string>> = {
	bar: m.reader_chart_kind_bar,
	line: m.reader_chart_kind_line,
	area: m.reader_chart_kind_area,
	pie: m.reader_chart_kind_pie
};

const PROBLEM_MESSAGES: Readonly<Record<ChartDataProblem, () => string>> = {
	noData: m.reader_chart_no_data,
	pieSeries: m.reader_chart_pie_series,
	pieNegative: m.reader_chart_pie_negative,
	pieSum: m.reader_chart_pie_sum
};

export function describeDataProblem(problem: ChartDataProblem | undefined): string {
	return problem ? PROBLEM_MESSAGES[problem]() : m.reader_chart_unknown_kind();
}

export function describeChart(
	chart: ResolvedChart,
	kind: ChartKind,
	formatValue: NumberFormatter
): string {
	if (chart.description) return [chart.title, chart.description].filter(Boolean).join('. ');
	const numbers = listChartNumbers(chart.series);
	const summary = m.reader_chart_summary({
		kind: KIND_NAMES[kind](),
		categories: chart.categories.length,
		series: chart.series.length,
		min: appendUnit(formatValue(Math.min(...numbers)), chart.unit),
		max: appendUnit(formatValue(Math.max(...numbers)), chart.unit)
	});
	return [chart.title, summary].filter(Boolean).join('. ');
}
