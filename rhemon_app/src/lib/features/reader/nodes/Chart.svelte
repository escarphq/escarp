<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ChartColumn from '@lucide/svelte/icons/chart-column';
	import {
		findChartDataProblem,
		readChart,
		type ResolvedChart
	} from '#lib/features/documents/charts.ts';
	import { hasInlineContent } from '#lib/features/documents/content.ts';
	import type { ChartNode } from '#lib/features/documents/types.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale, getTextDirection } from '#lib/paraglide/runtime.js';
	import { resolveChartBackground } from '../chart/background.ts';
	import CartesianPlot from '../chart/CartesianPlot.svelte';
	import ChartLegend, { type LegendEntry } from '../chart/ChartLegend.svelte';
	import ChartTable from '../chart/ChartTable.svelte';
	import { describeChart, describeDataProblem } from '../chart/describe.ts';
	import { createNumberFormatter, createShareFormatter } from '../chart/numbers.ts';
	import { layoutSlices } from '../chart/pie.ts';
	import PiePlot from '../chart/PiePlot.svelte';
	import { formatPaintProperties } from '../chart/series-style.ts';
	import type { NodeProps } from '../context.ts';
	import Frame from '../Frame.svelte';
	import InlineContent from '../InlineContent.svelte';

	let { id, node, context }: NodeProps<ChartNode> = $props();

	const scope = $props.id();
	const formatValue = createNumberFormatter(getLocale());
	const formatShare = createShareFormatter(getLocale());

	const chart = $derived(readChart(node));
	const problem = $derived(findChartDataProblem(chart));
	const kind = $derived(problem ? undefined : chart.kind);
	const slices = $derived(kind === 'pie' ? layoutSlices(chart.series[0].values) : []);
	const legendEntries = $derived(listLegendEntries(chart));
	const legendPlace = $derived(
		chart.legend ?? (kind === 'pie' || chart.series.length > 1 ? 'bottom' : 'none')
	);
	const paints = $derived(
		formatPaintProperties(
			kind === 'pie'
				? chart.categories.map(() => undefined)
				: chart.series.map(({ color }) => color)
		)
	);
	const background = $derived(resolveChartBackground(node.style));
	const hasCaption = $derived(hasInlineContent(node.caption));

	function listLegendEntries({ series, categories }: ResolvedChart): LegendEntry[] {
		if (kind !== 'pie') return series.map(({ name }, index) => ({ index, label: name }));
		return slices.map(({ category, share }) => ({
			index: category,
			label: categories[category],
			detail: formatShare(share)
		}));
	}
</script>

{#snippet legend(place: 'top' | 'bottom')}
	{#if kind && legendPlace === place}
		<ChartLegend {scope} {kind} entries={legendEntries} />
	{/if}
{/snippet}

<Frame {id} {node} {context} kind="chart">
	<figure
		class="chart"
		aria-labelledby={chart.title ? `${scope}-title` : undefined}
		data-theme={background?.theme}
		style={paints || undefined}
		style:--chart-surface={background?.color}
	>
		<div class="view">
			{#if chart.title}
				<p id="{scope}-title" class="title">{chart.title}</p>
			{/if}
			{@render legend('top')}
			{#if !kind}
				<div class="unavailable" data-chart-problem={problem ?? 'kind'}>
					<ChartColumn class="unavailable-icon" aria-hidden="true" />
					<p lang={getLocale()} dir={getTextDirection()}>{describeDataProblem(problem)}</p>
				</div>
			{:else if kind === 'pie'}
				<PiePlot
					{chart}
					{slices}
					{legendEntries}
					{scope}
					label={describeChart(chart, kind, formatValue)}
					{formatValue}
					{formatShare}
				/>
			{:else}
				<CartesianPlot
					{chart}
					{kind}
					{scope}
					label={describeChart(chart, kind, formatValue)}
					{formatValue}
				/>
			{/if}
			{@render legend('bottom')}
			{#if problem !== 'noData'}
				<details class="data">
					<summary lang={getLocale()} dir={getTextDirection()}>{m.reader_chart_data()}</summary>
					<ChartTable {chart} title={chart.title || m.reader_chart_data()} {formatValue} />
				</details>
			{/if}
		</div>
		{#if hasCaption}
			<figcaption><InlineContent content={node.caption} {context} /></figcaption>
		{/if}
	</figure>
</Frame>

<style>
	.chart {
		--chart-surface: var(--color-background);
		--chart-summary-size: 2em;

		display: grid;
		grid-template-rows: minmax(0, 1fr) auto;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-2);
		min-inline-size: 0;
		font-size: max(var(--font-size-xs), calc(var(--font-size-sm) * var(--canvas-scale, 1)));
		line-height: var(--line-height-snug);
	}

	.chart[data-theme][data-theme] {
		background-color: transparent;
	}

	.view {
		position: relative;
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		min-inline-size: 0;
	}

	.title {
		font-size: 1.15em;
		font-weight: var(--font-weight-semibold);
		line-height: var(--line-height-snug);
		overflow-wrap: anywhere;
	}

	.unavailable {
		display: grid;
		flex: 1;
		place-content: center;
		justify-items: center;
		gap: var(--space-2);
		min-block-size: 8em;
		padding: var(--space-4);
		border: var(--border-width-thin) dashed var(--color-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface-muted);
		color: var(--color-text-muted);
		text-align: center;
	}

	.unavailable :global(.unavailable-icon) {
		inline-size: var(--size-icon-lg);
		block-size: var(--size-icon-lg);
	}

	.data summary {
		inline-size: fit-content;
		min-block-size: var(--chart-summary-size);
		color: var(--color-text-muted);
		line-height: var(--chart-summary-size);
		cursor: pointer;
	}

	.data summary:hover {
		color: var(--color-text);
	}

	@media print {
		.data:not([open]) {
			display: none;
		}
	}
</style>
