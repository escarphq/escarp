// SPDX-License-Identifier: AGPL-3.0-only

import {
	listChartNumbers,
	listChartProblems,
	readChart,
	type ChartProblem
} from '#lib/features/documents/charts.ts';
import { listKnownInlines } from '#lib/features/documents/content.ts';
import type { DocumentNode, NodeId } from '#lib/features/documents/types.ts';
import { m } from '#lib/paraglide/messages.js';
import type { Diagnostic } from './diagnostics.ts';

const PROBLEM_MESSAGES: Readonly<Record<ChartProblem, () => string>> = {
	title: m.studio_diagnostic_chart_title,
	noData: m.studio_diagnostic_chart_no_data,
	seriesName: m.studio_diagnostic_chart_series_name,
	pieSeries: m.studio_diagnostic_chart_pie_series,
	pieNegative: m.studio_diagnostic_chart_pie_negative,
	pieSum: m.studio_diagnostic_chart_pie_sum
};

function citesSource(caption: unknown): boolean {
	return listKnownInlines(caption).some(
		(inline) => inline.type === 'citation' && inline.sources.length > 0
	);
}

export function checkChart(nodeId: NodeId, node: DocumentNode): Diagnostic[] {
	const chart = readChart(node);
	const diagnostics = listChartProblems(chart).map((problem): Diagnostic => ({
		id: `chart-${problem}:${nodeId}`,
		severity: 'error',
		nodeId,
		message: PROBLEM_MESSAGES[problem]()
	}));
	if (listChartNumbers(chart.series).length === 0) return diagnostics;
	if (!citesSource(node.caption)) {
		diagnostics.push({
			id: `chart-source:${nodeId}`,
			severity: 'warning',
			nodeId,
			message: m.studio_diagnostic_chart_source()
		});
	}
	if (chart.description === '') {
		diagnostics.push({
			id: `chart-description:${nodeId}`,
			severity: 'info',
			nodeId,
			message: m.studio_diagnostic_chart_description()
		});
	}
	return diagnostics;
}
