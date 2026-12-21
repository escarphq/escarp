<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
	import {
		canStackChart,
		hasChartAxes,
		listChartNumbers,
		readChart
	} from '#lib/features/documents/charts.ts';
	import type { ChartLegend, DocumentNode, NodeId } from '#lib/features/documents/types.ts';
	import { findPaletteColor } from '#lib/features/reader/chart/series-style.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import ColorField from '../inspector/ColorField.svelte';
	import { joinFill, splitFill, type HexInput } from '../inspector/fill.ts';
	import FieldRow from '../ui/FieldRow.svelte';
	import IconButton from '../ui/IconButton.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import SelectField from '../ui/SelectField.svelte';
	import TextField from '../ui/TextField.svelte';
	import Toggle from '../ui/Toggle.svelte';
	import {
		changeChart,
		mergeAxis,
		setSeriesColor,
		type ChartFields,
		type ChartPreviewStore
	} from './chart-actions.ts';
	import { readChartData } from './chart-data.ts';
	import { formatChartInput, getDecimalSeparator, parseChartNumber } from './number-input.ts';

	interface Props {
		id: NodeId;
		node: DocumentNode;
		store: ChartPreviewStore;
	}

	type LegendChoice = ChartLegend | 'automatic';
	type Bound = 'min' | 'max';

	const FULL_OPACITY = 100;
	const DECIMAL = getDecimalSeparator(getLocale());

	let { id, node, store }: Props = $props();

	let rangeProblem = $state('');

	const chart = $derived(readChart(node));
	const data = $derived(readChartData(node));
	const pie = $derived(chart.kind === 'pie');
	const legendOptions = $derived<{ value: LegendChoice; label: string }[]>([
		{ value: 'automatic', label: m.studio_chart_legend_automatic() },
		{ value: 'top', label: m.studio_chart_legend_top() },
		{ value: 'bottom', label: m.studio_chart_legend_bottom() },
		{ value: 'none', label: m.studio_chart_legend_none() }
	]);
	const legendNote = $derived.by(() => {
		if (chart.legend !== 'none' || (!pie && chart.series.length < 2)) return '';
		return chart.kind === 'bar'
			? m.studio_chart_legend_missing_note()
			: m.studio_chart_legend_direct_note();
	});
	const rangeNote = $derived.by(() => {
		const { min = -Infinity, max = Infinity } = chart;
		if (min === -Infinity && max === Infinity) return '';
		if (chart.kind !== 'line' && (min > 0 || max < 0)) return m.studio_chart_range_zero_note();
		const cut =
			!chart.stacked && listChartNumbers(chart.series).some((value) => value < min || value > max);
		return cut ? m.studio_chart_range_cut_note() : '';
	});

	function changeDesign(fields: ChartFields) {
		store.commit(changeChart({ id, node }, m.studio_history_chart_design(), fields));
	}

	function changeBound(bound: Bound, text: string) {
		const parsed = parseChartNumber(text, DECIMAL);
		if (parsed.kind === 'invalid') {
			rangeProblem = m.studio_chart_invalid_value({ text: text.trim() });
			return;
		}
		const next = { min: chart.min, max: chart.max, [bound]: parsed.value ?? undefined };
		if (next.min !== undefined && next.max !== undefined && next.min >= next.max) {
			rangeProblem = m.studio_chart_range_order();
			return;
		}
		rangeProblem = '';
		changeDesign({ yAxis: mergeAxis(node, 'yAxis', { [bound]: next[bound] }) });
	}

	function colorTransaction(column: number, { color, opacity }: HexInput) {
		const current = splitFill(chart.series[column].color)?.opacity;
		const fill = joinFill(color, opacity ?? current ?? FULL_OPACITY);
		return setSeriesColor({ id, node }, data, column, fill);
	}
</script>

{#snippet toggle(field: 'horizontal' | 'stacked' | 'values', label: string, checked: boolean)}
	<FieldRow {label}>
		<Toggle
			{label}
			{checked}
			onchange={(enabled: boolean) => changeDesign({ [field]: enabled ? true : undefined })}
		/>
	</FieldRow>
{/snippet}

<PanelSection title={m.studio_chart_display()}>
	{#if chart.kind === 'bar'}
		{@render toggle('horizontal', m.studio_chart_horizontal(), chart.horizontal)}
	{/if}
	{#if canStackChart(chart.kind)}
		{@render toggle('stacked', m.studio_chart_stacked(), chart.stacked)}
	{/if}
	{@render toggle('values', m.studio_chart_values(), chart.showValues)}
	<SelectField
		label={m.studio_chart_legend()}
		options={legendOptions}
		value={chart.legend ?? 'automatic'}
		onchange={(legend: LegendChoice) =>
			changeDesign({ legend: legend === 'automatic' ? undefined : legend })}
	/>
	{#if legendNote}
		<p class="note">{legendNote}</p>
	{/if}
</PanelSection>
{#if hasChartAxes(chart.kind)}
	<PanelSection title={m.studio_chart_range()}>
		<FieldRow label={m.studio_chart_range_label()} columns={2}>
			<TextField
				label={m.studio_chart_range_min()}
				value={formatChartInput(chart.min ?? null, DECIMAL)}
				placeholder={m.studio_chart_range_min_placeholder()}
				oncommit={(text: string) => changeBound('min', text)}
			/>
			<TextField
				label={m.studio_chart_range_max()}
				value={formatChartInput(chart.max ?? null, DECIMAL)}
				placeholder={m.studio_chart_range_max_placeholder()}
				oncommit={(text: string) => changeBound('max', text)}
			/>
		</FieldRow>
		{#if rangeProblem}
			<p class="error" role="alert">{rangeProblem}</p>
		{/if}
		{#if rangeNote}
			<p class="note">{rangeNote}</p>
		{/if}
	</PanelSection>
{/if}
<PanelSection title={m.studio_chart_colors()}>
	{#if pie}
		<p class="note">{m.studio_chart_colors_pie_note()}</p>
	{:else if chart.series.length === 0}
		<p class="note">{m.studio_chart_colors_empty_note()}</p>
	{:else}
		{#each chart.series as { name, color }, column (column)}
			{@const label = name || m.studio_chart_series_name({ number: column + 1 })}
			<FieldRow {label}>
				<div class="color">
					<ColorField
						label={m.studio_chart_series_color({ series: label })}
						color={splitFill(color)?.color}
						fill={color ?? findPaletteColor(column)}
						placeholder={m.studio_chart_color_automatic()}
						onpreview={(picked: string) =>
							store.preview(colorTransaction(column, { color: picked }))}
						oncancel={() => store.cancelPreview()}
						oncommit={(input: HexInput) => store.commit(colorTransaction(column, input))}
					/>
					{#if color !== undefined}
						<IconButton
							icon={RotateCcw}
							label={m.studio_chart_color_reset({ series: label })}
							size="sm"
							onclick={() => store.commit(setSeriesColor({ id, node }, data, column, undefined))}
						/>
					{/if}
				</div>
			</FieldRow>
		{/each}
		<p class="note">{m.studio_chart_colors_note()}</p>
	{/if}
</PanelSection>

<style>
	.color {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-2);
	}

	.color > :global(:first-child) {
		flex: 1;
	}

	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}

	.error {
		color: var(--studio-danger);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>
