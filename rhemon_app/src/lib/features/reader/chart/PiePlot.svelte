<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { ResolvedChart } from '#lib/features/documents/charts.ts';
	import ChartLegend, { type LegendEntry } from './ChartLegend.svelte';
	import ChartPatterns from './ChartPatterns.svelte';
	import ChartReadout from './ChartReadout.svelte';
	import { appendUnit, type NumberFormatter } from './numbers.ts';
	import {
		formatSlicePath,
		locateSliceLabel,
		placeSliceLabels,
		type Slice,
		type SliceLabel
	} from './pie.ts';
	import { referFill } from './series-style.ts';

	interface Props {
		chart: ResolvedChart;
		slices: readonly Slice[];
		legendEntries: readonly LegendEntry[];
		scope: string;
		label: string;
		formatValue: NumberFormatter;
		formatShare: NumberFormatter;
	}

	const MIN_LABELED_SHARE = 0.05;
	const PATTERN_SCALE = 0.35;
	const SIDES = ['left', 'right'] as const;

	let { chart, slices, legendEntries, scope, label, formatValue, formatShare }: Props = $props();

	let active = $state<number | undefined>();

	const discScope = $derived(`${scope}-disc`);
	const direct = $derived(chart.legend === 'none');
	const indexes = $derived(slices.map(({ category }) => category));
	const sideLabels = $derived(direct ? placeSliceLabels(slices) : []);
	const activeSlice = $derived(active === undefined ? undefined : slices[active]);

	function describeSlice(index: number) {
		const { category, value, share } = slices[index];
		const amount = appendUnit(formatValue(value), chart.unit);
		return {
			title: '',
			entries: [
				{
					index: category,
					label: chart.categories[category],
					value: `${amount} (${formatShare(share)})`
				}
			]
		};
	}

	function leavePointer(event: PointerEvent) {
		if (event.pointerType !== 'touch') active = undefined;
	}
</script>

{#snippet nameSlice({ slice, position }: SliceLabel)}
	<span style:--position="{position}%">
		<span dir="auto">{chart.categories[slice.category]}</span>
		<span class="share">{formatShare(slice.share)}</span>
	</span>
{/snippet}

<div class={['chart-area', { direct }]} dir="ltr">
	{#each direct ? SIDES : [] as side (side)}
		<div class={['names', side]} aria-hidden="true">
			{#each sideLabels.filter((entry) => entry.side === side) as entry (entry.slice.category)}
				{@render nameSlice(entry)}
			{/each}
		</div>
	{/each}
	<div class="plot">
		<div class="disc">
			<svg class="marks" role="img" aria-label={label}>
				<ChartPatterns {scope} {indexes} />
				<ChartPatterns scope={discScope} {indexes} scale={PATTERN_SCALE} />
				<svg viewBox="0 0 100 100" width="100%" height="100%">
					{#each sideLabels as { slice, leader } (slice.category)}
						<path class="leader" d={leader} />
					{/each}
					{#each slices as slice, index (slice.category)}
						<!-- svelte-ignore a11y_no_static_element_interactions -->
						<path
							class={['slice', { active: active === index, whole: slice.share >= 1 }]}
							d={formatSlicePath(slice)}
							style:fill={referFill(discScope, slice.category)}
							onpointermove={() => (active = index)}
							onpointerdown={() => (active = index)}
							onpointerleave={leavePointer}
						/>
					{/each}
				</svg>
				{#if chart.showValues}
					{#each slices as slice (slice.category)}
						{#if slice.share >= MIN_LABELED_SHARE}
							{@const { x, y } = locateSliceLabel(slice)}
							<text class="value" x="{x}%" y="{y}%" dy="0.35em" text-anchor="middle">
								{formatValue(slice.value)}
							</text>
						{/if}
					{/each}
				{/if}
			</svg>
			<ChartReadout
				{scope}
				kind="pie"
				count={slices.length}
				bind:active
				position={activeSlice ? locateSliceLabel(activeSlice).x : 0}
				describe={describeSlice}
			/>
		</div>
	</div>
	{#if direct}
		<div class="narrow-legend">
			<ChartLegend {scope} kind="pie" entries={legendEntries} />
		</div>
	{/if}
</div>

<style>
	.chart-area {
		container: chart / inline-size;
		display: grid;
		flex: 1;
		grid-template-rows: minmax(0, 1fr) auto;
		grid-template-columns: minmax(0, 1fr);
		min-block-size: 0;
	}

	.plot {
		container-type: size;
		display: grid;
		place-items: center;
		min-block-size: var(--chart-plot-size, clamp(13rem, 48cqi, 20rem));
	}

	.disc {
		position: relative;
		inline-size: min(100cqi, 100cqb);
		aspect-ratio: 1;
	}

	.disc:has(:global(.probe:focus-visible)) {
		outline: var(--border-width-thick) solid var(--color-focus-ring);
		outline-offset: var(--border-width-thick);
	}

	.marks {
		position: absolute;
		inset: 0;
		inline-size: 100%;
		block-size: 100%;
		overflow: visible;
	}

	.slice {
		stroke: var(--chart-surface);
		stroke-linejoin: round;
		stroke-width: 2px;
		vector-effect: non-scaling-stroke;
	}

	.whole {
		stroke: none;
	}

	.active {
		fill-opacity: 0.85;
	}

	.leader {
		fill: none;
		stroke: var(--color-control-border);
		stroke-width: 1px;
		vector-effect: non-scaling-stroke;
	}

	.value {
		fill: var(--color-text);
		stroke: var(--chart-surface);
		stroke-linejoin: round;
		stroke-width: 0.25em;
		paint-order: stroke;
		pointer-events: none;
	}

	.names {
		display: none;
	}

	@container chart (width >= 28em) {
		.direct .plot {
			grid-column: 2;
			inline-size: min(52cqi, 22em);
		}

		.narrow-legend {
			display: none;
		}

		.names {
			display: grid;
			grid-row: 1;
			line-height: var(--line-height-tight);
		}

		.left {
			grid-column: 1;
			text-align: end;
		}

		.right {
			grid-column: 3;
		}

		.names > span {
			position: relative;
			grid-area: 1 / 1;
			align-self: start;
			inset-block-start: var(--position);
			padding-inline: 0.4em;
			overflow-wrap: anywhere;
			translate: 0 -50%;
		}
	}

	.share {
		color: var(--color-text-muted);
	}

	.direct {
		grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
	}

	@container chart (width < 28em) {
		.direct .plot,
		.narrow-legend {
			grid-column: 1 / -1;
		}

		.direct .leader {
			display: none;
		}
	}
</style>
