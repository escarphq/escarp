// SPDX-License-Identifier: AGPL-3.0-only

import ChartArea from '@lucide/svelte/icons/chart-area';
import ChartColumn from '@lucide/svelte/icons/chart-column';
import ChartLine from '@lucide/svelte/icons/chart-line';
import ChartPie from '@lucide/svelte/icons/chart-pie';
import type { ChartDataProblem } from '#lib/features/documents/charts.ts';
import type { ChartKind } from '#lib/features/documents/types.ts';
import { m } from '#lib/paraglide/messages.js';
import type { StudioIcon } from '../ui/icon.ts';

interface ChartKindOption {
	value: ChartKind;
	icon: StudioIcon;
	readonly label: string;
}

export const CHART_KIND_OPTIONS: readonly ChartKindOption[] = [
	{
		value: 'bar',
		icon: ChartColumn,
		get label() {
			return m.studio_chart_kind_bar();
		}
	},
	{
		value: 'line',
		icon: ChartLine,
		get label() {
			return m.studio_chart_kind_line();
		}
	},
	{
		value: 'area',
		icon: ChartArea,
		get label() {
			return m.studio_chart_kind_area();
		}
	},
	{
		value: 'pie',
		icon: ChartPie,
		get label() {
			return m.studio_chart_kind_pie();
		}
	}
];

const PIE_ADVICE: Readonly<Partial<Record<ChartDataProblem, () => string>>> = {
	pieSeries: m.studio_chart_pie_series_advice,
	pieNegative: m.studio_chart_pie_negative_advice,
	pieSum: m.studio_chart_pie_sum_advice
};

export function describePieAdvice(problem: ChartDataProblem | undefined): string | undefined {
	return problem && PIE_ADVICE[problem]?.();
}
