<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { ResolvedChart } from '#lib/features/documents/charts.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale, getTextDirection } from '#lib/paraglide/runtime.js';
	import type { NumberFormatter } from './numbers.ts';

	interface Props {
		chart: ResolvedChart;
		title: string;
		formatValue: NumberFormatter;
	}

	let { chart, title, formatValue }: Props = $props();

	const language = getLocale();
	const direction = getTextDirection();

	function describeHeader(name: string): string {
		const label = name || (chart.series.length === 1 ? chart.valueTitle : '');
		if (label === '' || chart.unit === '') return label || chart.unit;
		return m.reader_chart_axis_title({ title: label, unit: chart.unit });
	}
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="scroller" role="region" aria-label={title} tabindex="0">
	<table>
		<thead>
			<tr>
				<th scope="col">
					{#if chart.categoryTitle}
						{chart.categoryTitle}
					{:else}
						<span lang={language} dir={direction}>{m.reader_chart_category()}</span>
					{/if}
				</th>
				{#each chart.series as { name }, index (index)}
					{@const header = describeHeader(name)}
					<th scope="col" class="number">
						{#if header}
							{header}
						{:else}
							<span lang={language} dir={direction}>{m.reader_chart_value()}</span>
						{/if}
					</th>
				{/each}
			</tr>
		</thead>
		<tbody>
			{#each chart.categories as category, row (row)}
				<tr>
					<th scope="row">{category}</th>
					{#each chart.series as { values }, index (index)}
						{@const value = values[row]}
						<td class="number">
							{#if value === null}
								<span class="missing" aria-hidden="true">–</span>
								<span class="visually-hidden" lang={language}>{m.reader_chart_no_value()}</span>
							{:else}
								{formatValue(value)}
							{/if}
						</td>
					{/each}
				</tr>
			{/each}
		</tbody>
	</table>
</div>

<style>
	.scroller {
		position: var(--chart-table-position, static);
		inset: 0 0 var(--chart-summary-size);
		z-index: 2;
		max-block-size: var(--chart-table-size, 24rem);
		overflow: auto;
		background-color: var(--chart-surface);
		overscroll-behavior: contain;
	}

	table {
		inline-size: 100%;
		border-collapse: collapse;
		line-height: var(--line-height-snug);
	}

	th,
	td {
		padding: 0.35em 0.6em;
		border-block-end: var(--border-width-thin) solid var(--color-border);
		text-align: start;
		vertical-align: baseline;
	}

	thead th {
		position: sticky;
		inset-block-start: 0;
		background-color: var(--chart-surface);
		font-weight: var(--font-weight-semibold);
	}

	tbody th {
		font-weight: var(--font-weight-regular);
	}

	.number {
		text-align: end;
	}

	.missing {
		color: var(--color-text-muted);
	}
</style>
