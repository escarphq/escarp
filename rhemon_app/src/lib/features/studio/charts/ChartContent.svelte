<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Maximize2 from '@lucide/svelte/icons/maximize-2';
	import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
	import { findChartDataProblem, hasChartAxes, readChart } from '#lib/features/documents/charts.ts';
	import {
		MAX_CHART_LABEL_LENGTH,
		MAX_CHART_TITLE_LENGTH,
		MAX_CHART_UNIT_LENGTH,
		MAX_ALT_LENGTH
	} from '#lib/features/documents/limits.ts';
	import type { ChartKind, DocumentNode, NodeId } from '#lib/features/documents/types.ts';
	import { m } from '#lib/paraglide/messages.js';
	import FieldRow from '../ui/FieldRow.svelte';
	import IconButton from '../ui/IconButton.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import Segmented from '../ui/Segmented.svelte';
	import TextField from '../ui/TextField.svelte';
	import {
		changeChart,
		changeChartData,
		mergeAxis,
		switchChartKind,
		type ChartFields,
		type ChartStore
	} from './chart-actions.ts';
	import { readChartData, type ChartData } from './chart-data.ts';
	import { CHART_KIND_OPTIONS, describePieAdvice } from './chart-kinds.ts';
	import ChartDataDialog from './ChartDataDialog.svelte';
	import ChartDataGrid from './ChartDataGrid.svelte';

	interface Props {
		id: NodeId;
		node: DocumentNode;
		store: ChartStore;
		dataOpen?: boolean;
	}

	let { id, node, store, dataOpen = $bindable(false) }: Props = $props();

	const chart = $derived(readChart(node));
	const data = $derived(readChartData(node));
	const advice = $derived(describePieAdvice(findChartDataProblem(chart)));

	function changeText(fields: ChartFields) {
		store.commit(changeChart({ id, node }, m.studio_history_chart_text(), fields));
	}

	function changeData(changed: ChartData, label: string) {
		store.commit(changeChartData({ id, node }, label, changed));
	}

	function readOptional(text: string): string | undefined {
		return text.trim() || undefined;
	}
</script>

<PanelSection title={m.studio_chart_section()}>
	<Segmented
		label={m.studio_chart_kind()}
		options={CHART_KIND_OPTIONS}
		value={chart.kind}
		onchange={(kind: ChartKind) => switchChartKind(store, { id, node }, kind)}
	/>
	{#if advice}
		<p class="advice" role="status">
			<TriangleAlert class="studio-icon" aria-hidden="true" />
			<span>{advice}</span>
		</p>
	{/if}
	<FieldRow label={m.studio_chart_title()}>
		<TextField
			label={m.studio_chart_title()}
			value={chart.title}
			placeholder={m.studio_chart_title_placeholder()}
			maxlength={MAX_CHART_TITLE_LENGTH}
			oncommit={(text: string) => changeText({ title: text.trim() })}
		/>
	</FieldRow>
	<FieldRow label={m.studio_chart_unit()}>
		<TextField
			label={m.studio_chart_unit()}
			value={chart.unit}
			placeholder={m.studio_chart_unit_placeholder()}
			maxlength={MAX_CHART_UNIT_LENGTH}
			oncommit={(text: string) => changeText({ unit: readOptional(text) })}
		/>
	</FieldRow>
	{#if hasChartAxes(chart.kind)}
		<FieldRow label={m.studio_chart_category_axis()}>
			<TextField
				label={m.studio_chart_category_axis_label()}
				value={chart.categoryTitle}
				placeholder={m.studio_chart_category_axis_placeholder()}
				maxlength={MAX_CHART_LABEL_LENGTH}
				oncommit={(text: string) =>
					changeText({ xAxis: mergeAxis(node, 'xAxis', { title: readOptional(text) }) })}
			/>
		</FieldRow>
		<FieldRow label={m.studio_chart_value_axis()}>
			<TextField
				label={m.studio_chart_value_axis_label()}
				value={chart.valueTitle}
				placeholder={m.studio_chart_value_axis_placeholder()}
				maxlength={MAX_CHART_LABEL_LENGTH}
				oncommit={(text: string) =>
					changeText({ yAxis: mergeAxis(node, 'yAxis', { title: readOptional(text) }) })}
			/>
		</FieldRow>
	{/if}
</PanelSection>
<PanelSection title={m.studio_chart_data()}>
	{#snippet actions()}
		<IconButton
			icon={Maximize2}
			label={m.studio_chart_data_expand()}
			size="sm"
			onclick={() => (dataOpen = true)}
		/>
	{/snippet}
	{#key id}
		<ChartDataGrid
			{data}
			height="16rem"
			onchange={changeData}
			onundo={() => store.undo?.()}
			onredo={() => store.redo?.()}
		/>
	{/key}
</PanelSection>
<PanelSection title={m.studio_chart_description()} note={m.studio_chart_description_note()}>
	<TextField
		label={m.studio_chart_description()}
		value={chart.description}
		multiline
		maxlength={MAX_ALT_LENGTH}
		placeholder={m.studio_chart_description_placeholder()}
		oncommit={(text: string) => changeText({ description: readOptional(text) })}
	/>
</PanelSection>
{#if dataOpen}
	<ChartDataDialog
		{data}
		onchange={changeData}
		onundo={() => store.undo?.()}
		onredo={() => store.redo?.()}
		onclose={() => (dataOpen = false)}
	/>
{/if}

<style>
	.advice {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr);
		gap: var(--studio-gap-3);
		color: var(--studio-text);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}

	.advice :global(.studio-icon) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
		color: var(--studio-warning);
	}
</style>
