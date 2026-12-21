// SPDX-License-Identifier: AGPL-3.0-only

import {
	canStackChart,
	CHART_KINDS,
	CHART_LEGENDS,
	hasChartAxes,
	isChartValue
} from '#lib/features/documents/charts.ts';
import {
	MAX_CHART_CATEGORIES,
	MAX_CHART_DESCRIPTION_LENGTH,
	MAX_CHART_LABEL_LENGTH,
	MAX_CHART_SERIES,
	MAX_CHART_TITLE_LENGTH,
	MAX_CHART_UNIT_LENGTH
} from '#lib/features/documents/limits.ts';
import type { ChartNode, DocumentNode } from '#lib/features/documents/types.ts';
import {
	createChoiceRule,
	createLineRule,
	createListRule,
	createRecordRule,
	isColor,
	isFlag,
	type FieldRules
} from './value-rules.ts';

const isLabel = createLineRule(MAX_CHART_LABEL_LENGTH);

export const CHART_FIELDS: FieldRules = {
	chart: createChoiceRule(...CHART_KINDS),
	title: createLineRule(MAX_CHART_TITLE_LENGTH),
	categories: createListRule(isLabel, 0, MAX_CHART_CATEGORIES),
	series: createListRule(
		createRecordRule(
			{ name: isLabel, values: createListRule((value) => value === null || isChartValue(value)) },
			{ color: isColor }
		),
		0,
		MAX_CHART_SERIES
	)
};

export const OPTIONAL_CHART_FIELDS: FieldRules = {
	description: createLineRule(MAX_CHART_DESCRIPTION_LENGTH),
	unit: createLineRule(MAX_CHART_UNIT_LENGTH),
	xAxis: createRecordRule({}, { title: isLabel }),
	yAxis: createRecordRule({}, { title: isLabel, min: isChartValue, max: isChartValue }),
	horizontal: isFlag,
	stacked: isFlag,
	values: isFlag,
	legend: createChoiceRule(...CHART_LEGENDS)
};

export function isConsistentChart(node: DocumentNode): boolean {
	const { chart, categories, series, xAxis, yAxis, horizontal, stacked } = node as ChartNode;
	const { min, max } = yAxis ?? {};
	return (
		series.every(({ values }) => values.length === categories.length) &&
		(hasChartAxes(chart) || (xAxis === undefined && yAxis === undefined)) &&
		(min === undefined || max === undefined || min < max) &&
		(horizontal !== true || chart === 'bar') &&
		(stacked !== true || canStackChart(chart))
	);
}
