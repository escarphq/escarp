<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { ResolvedChart } from '#lib/features/documents/charts.ts';
	import type { ChartKind } from '#lib/features/documents/types.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { layoutCartesianChart } from './cartesian.ts';
	import ChartPatterns from './ChartPatterns.svelte';
	import ChartReadout from './ChartReadout.svelte';
	import { locateCategory } from './marks.ts';
	import { appendUnit, type NumberFormatter } from './numbers.ts';
	import SeriesKey from './SeriesKey.svelte';
	import { findMarkerPath, referFill, referPaint } from './series-style.ts';

	interface Props {
		chart: ResolvedChart;
		kind: ChartKind;
		scope: string;
		label: string;
		formatValue: NumberFormatter;
	}

	let { chart, kind, scope, label, formatValue }: Props = $props();

	let active = $state<number | undefined>();

	const count = $derived(chart.categories.length);
	const horizontal = $derived(chart.horizontal);
	const layout = $derived(layoutCartesianChart(chart, formatValue, getLocale()));
	const labelTiers = $derived(
		layout.labelTiers
			.flatMap(({ step, upright, reach }, tier) => [
				`--span-${tier}: ${(step / count) * 100}%`,
				`--mode-${tier}: ${upright ? 'vertical-rl' : 'horizontal-tb'}`,
				`--turn-${tier}: ${upright ? '180deg' : '0deg'}`,
				`--reach-${tier}: ${reach}em`
			])
			.join('; ')
	);
	const valueTitle = $derived.by(() => {
		if (chart.valueTitle === '' || chart.unit === '') return chart.valueTitle || chart.unit;
		return m.reader_chart_axis_title({ title: chart.valueTitle, unit: chart.unit });
	});
	const activePosition = $derived(locateCategory(active ?? 0, count));

	function describeCategory(category: number) {
		return {
			title: chart.categories[category] ?? '',
			entries: chart.series.flatMap(({ name, values }, index) => {
				const value = values[category];
				if (value === null || value === undefined) return [];
				return [{ index, label: name, value: appendUnit(formatValue(value), chart.unit) }];
			})
		};
	}

	function trackPointer(event: PointerEvent & { currentTarget: HTMLElement }) {
		const { left, top, width, height } = event.currentTarget.getBoundingClientRect();
		const share = horizontal ? (event.clientY - top) / height : (event.clientX - left) / width;
		active = Math.min(Math.max(Math.floor(share * count), 0), count - 1);
	}

	function leavePointer(event: PointerEvent) {
		if (event.pointerType !== 'touch') active = undefined;
	}
</script>

{#snippet axisTitle(text: string, place: 'before' | 'after')}
	{#if text}
		<p class={['axis-title', place]} dir="auto" aria-hidden="true">{text}</p>
	{/if}
{/snippet}

<div
	class={[
		'chart-area',
		horizontal ? 'horizontal' : 'vertical',
		{ labeled: layout.valueLabels.length > 0 }
	]}
	dir="ltr"
	style={labelTiers || undefined}
	style:--rows-height="{layout.rowsHeight}em"
	style:--end-margin="{layout.endMargin}em"
>
	{@render axisTitle(horizontal ? chart.categoryTitle : valueTitle, 'before')}
	<div class="value-axis" aria-hidden="true">
		{#each layout.ticks as { value, position, label: text, tier } (value)}
			{#if tier !== Infinity}
				<span data-tier={tier} style:--position="{position}%">{text}</span>
			{/if}
		{/each}
	</div>
	<div class="category-axis" aria-hidden="true">
		{#each layout.categoryLabels as { index, position, text, tier } (index)}
			<span data-tier={tier} style:--position="{position}%">
				<span class="text" dir="auto">{text}</span>
			</span>
		{/each}
	</div>
	<!-- svelte-ignore a11y_no_static_element_interactions -->
	<div
		class="plot"
		onpointermove={trackPointer}
		onpointerdown={trackPointer}
		onpointerleave={leavePointer}
	>
		<svg class="marks" role="img" aria-label={label}>
			<ChartPatterns {scope} indexes={chart.series.map((_, index) => index)} />
			{#each layout.ticks as { value, position } (value)}
				<line
					class={['grid', { baseline: position === layout.baseline }]}
					x1={horizontal ? `${position}%` : 0}
					x2={horizontal ? `${position}%` : '100%'}
					y1={horizontal ? 0 : `${position}%`}
					y2={horizontal ? '100%' : `${position}%`}
				/>
			{/each}
			{#if active !== undefined}
				<rect
					class="band"
					x={horizontal ? 0 : `${activePosition - 50 / count}%`}
					y={horizontal ? `${activePosition - 50 / count}%` : 0}
					width={horizontal ? '100%' : `${100 / count}%`}
					height={horizontal ? `${100 / count}%` : '100%'}
				/>
			{/if}
			{#each layout.bars as bar (`${bar.series}-${bar.category}`)}
				<rect
					class={['bar', bar.direction, { tip: bar.outermost, raised: bar.raised }]}
					x="{bar.x}%"
					y="{bar.y}%"
					width="{bar.width}%"
					height="{bar.height}%"
					style:fill={referFill(scope, bar.series)}
				/>
			{/each}
			{#if chart.stacked}
				{#each layout.shapes as { index, area } (index)}
					<clipPath id="{scope}-area-{index}" clipPathUnits="objectBoundingBox">
						<path d={area} transform="scale(0.01)" />
					</clipPath>
					<rect
						width="100%"
						height="100%"
						clip-path="url(#{scope}-area-{index})"
						style:fill={referFill(scope, index)}
					/>
				{/each}
			{/if}
			<svg
				viewBox="0 0 100 100"
				width="100%"
				height="100%"
				preserveAspectRatio="none"
				overflow={layout.clipped ? 'hidden' : 'visible'}
			>
				{#each chart.stacked ? [] : layout.shapes as { index, area } (index)}
					{#if area !== undefined}
						<path class="wash" d={area} style:fill={referPaint(index)} />
					{/if}
				{/each}
				{#each layout.shapes as { index, line } (index)}
					<path
						class={['line', { edge: chart.stacked }]}
						d={line}
						style:stroke={chart.stacked ? undefined : referPaint(index)}
					/>
				{/each}
			</svg>
			{#each layout.shapes as { index, markers } (index)}
				{#if markers.length > 0}
					<defs>
						<svg
							id="{scope}-marker-{index}"
							x="-0.45em"
							y="-0.45em"
							width="0.9em"
							height="0.9em"
							viewBox="-6 -6 12 12"
						>
							<path class="marker" d={findMarkerPath(index)} style:fill={referPaint(index)} />
						</svg>
					</defs>
					{#each markers as { x, y } (x)}
						<use href="#{scope}-marker-{index}" x="{x}%" y="{y}%" />
					{/each}
				{/if}
			{/each}
			{#each layout.valueLabels as { x, y, shiftX, shiftY, anchor, text, tier }, index (index)}
				<text
					class="value"
					data-tier={tier}
					x="{x}%"
					y="{y}%"
					dx="{shiftX}em"
					dy="{shiftY}em"
					text-anchor={anchor}
				>
					{text}
				</text>
			{/each}
		</svg>
		<ChartReadout
			{scope}
			{kind}
			{count}
			bind:active
			position={horizontal ? 50 : activePosition}
			describe={describeCategory}
		/>
	</div>
	{#if layout.endLabels.length > 0}
		<div class="end-labels" aria-hidden="true">
			{#each layout.endLabels as { index, position } (index)}
				<span style:--position="{position}%">
					<SeriesKey {scope} {index} {kind} />
					<span dir="auto">{chart.series[index].name}</span>
				</span>
			{/each}
		</div>
	{/if}
	{@render axisTitle(horizontal ? valueTitle : chart.categoryTitle, 'after')}
</div>

<style>
	.chart-area {
		container: chart / inline-size;
		display: grid;
		flex: 1;
		grid-template-areas:
			'before before before'
			'start plot end'
			'. below .'
			'. after .';
		grid-template-rows: auto minmax(0, 1fr) auto auto;
		grid-template-columns: auto minmax(0, 1fr) auto;
		min-block-size: 0;
	}

	.axis-title {
		color: var(--color-text-muted);
	}

	.before {
		grid-area: before;
		margin-block-end: 0.25em;
	}

	.after {
		grid-area: after;
		margin-block-start: var(--space-1);
		text-align: end;
	}

	.vertical .after {
		text-align: center;
	}

	.plot {
		position: relative;
		grid-area: plot;
		min-block-size: var(--chart-plot-size, clamp(13rem, 48cqi, 22rem));
	}

	.vertical :is(.plot, .value-axis, .end-labels) {
		margin-block-start: 0.5em;
	}

	.vertical.labeled :is(.plot, .value-axis, .end-labels) {
		margin-block-start: 1em;
	}

	.horizontal .plot {
		min-block-size: max(var(--chart-plot-size, 0px), var(--rows-height));
	}

	.horizontal :is(.plot, .value-axis) {
		margin-inline-end: var(--end-margin);
	}

	.plot:has(:global(.probe:focus-visible)) {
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

	.value-axis,
	.category-axis,
	.end-labels {
		display: grid;
		color: var(--color-text-muted);
		line-height: var(--line-height-tight);
	}

	.value-axis > *,
	.category-axis > *,
	.end-labels > * {
		position: relative;
		grid-area: 1 / 1;
	}

	.vertical .value-axis {
		grid-area: start;
		padding-inline-end: 0.6em;
	}

	.vertical .value-axis > *,
	.end-labels > * {
		align-self: start;
		justify-self: end;
		inset-block-start: var(--position);
		translate: 0 -50%;
	}

	.vertical .category-axis {
		--span: var(--span-6);
		--mode: var(--mode-6);
		--turn: var(--turn-6);
		--reach: var(--reach-6);

		grid-area: below;
		padding-block-start: 0.5em;
	}

	.vertical .category-axis > * {
		display: flex;
		align-items: flex-start;
		justify-content: center;
		inset-inline-start: calc(var(--position) - var(--span) / 2);
		inline-size: var(--span);
		padding-inline: 0.15em;
	}

	.vertical .text {
		max-block-size: 3.5em;
		max-inline-size: var(--reach);
		overflow: hidden;
		rotate: var(--turn);
		text-align: center;
		text-overflow: ellipsis;
		writing-mode: var(--mode);
	}

	.horizontal .value-axis {
		grid-area: below;
		padding-block-start: 0.5em;
	}

	.horizontal .value-axis > * {
		justify-self: start;
		inset-inline-start: var(--position);
		translate: -50% 0;
		white-space: nowrap;
	}

	.horizontal .category-axis {
		grid-area: start;
		max-inline-size: 40cqi;
		padding-inline-end: 0.6em;
	}

	.horizontal .category-axis > * {
		align-self: start;
		justify-self: end;
		inset-block-start: var(--position);
		translate: 0 -50%;
	}

	.horizontal .text {
		display: -webkit-box;
		overflow: hidden;
		text-align: end;
		overflow-wrap: anywhere;
		-webkit-box-orient: vertical;
		-webkit-line-clamp: 2;
		line-clamp: 2;
	}

	.end-labels {
		grid-area: end;
		max-inline-size: 32cqi;
		padding-inline-start: 0.6em;
		color: var(--color-text);
	}

	.end-labels > * {
		display: flex;
		align-items: center;
		justify-self: start;
		gap: 0.4em;
		overflow-wrap: anywhere;
	}

	.grid {
		stroke: var(--color-border);
		stroke-width: 1px;
	}

	.baseline {
		stroke: var(--color-control-border);
	}

	.band {
		fill: var(--color-text);
		fill-opacity: 0.06;
	}

	.bar {
		clip-path: inset(var(--bar-gap, 0) round var(--bar-corners, 0));
	}

	.up.tip {
		--bar-corners: 3px 3px 0 0;
	}

	.down.tip {
		--bar-corners: 0 0 3px 3px;
	}

	.right.tip {
		--bar-corners: 0 3px 3px 0;
	}

	.left.tip {
		--bar-corners: 3px 0 0 3px;
	}

	.up.raised {
		--bar-gap: 0 0 2px;
	}

	.down.raised {
		--bar-gap: 2px 0 0;
	}

	.right.raised {
		--bar-gap: 0 0 0 2px;
	}

	.left.raised {
		--bar-gap: 0 2px 0 0;
	}

	.wash {
		fill-opacity: 0.2;
	}

	.line {
		fill: none;
		stroke-linecap: round;
		stroke-linejoin: round;
		stroke-width: max(2px, 0.14em);
		vector-effect: non-scaling-stroke;
	}

	.edge {
		stroke: var(--chart-surface);
	}

	.marker {
		stroke: var(--chart-surface);
		stroke-width: 1.5;
		paint-order: stroke;
	}

	.value {
		fill: var(--color-text);
		stroke: var(--chart-surface);
		stroke-linejoin: round;
		stroke-width: 0.25em;
		paint-order: stroke;
	}

	@container chart (width < 76em) {
		.vertical .category-axis {
			--span: var(--span-5);
			--mode: var(--mode-5);
			--turn: var(--turn-5);
			--reach: var(--reach-5);
		}

		.chart-area [data-tier='6'] {
			display: none;
		}
	}

	@container chart (width < 56em) {
		.vertical .category-axis {
			--span: var(--span-4);
			--mode: var(--mode-4);
			--turn: var(--turn-4);
			--reach: var(--reach-4);
		}

		.chart-area [data-tier='5'] {
			display: none;
		}
	}

	@container chart (width < 40em) {
		.vertical .category-axis {
			--span: var(--span-3);
			--mode: var(--mode-3);
			--turn: var(--turn-3);
			--reach: var(--reach-3);
		}

		.chart-area [data-tier='4'] {
			display: none;
		}
	}

	@container chart (width < 34em) {
		.vertical .category-axis {
			--span: var(--span-2);
			--mode: var(--mode-2);
			--turn: var(--turn-2);
			--reach: var(--reach-2);
		}

		.chart-area [data-tier='3'] {
			display: none;
		}
	}

	@container chart (width < 28em) {
		.vertical .category-axis {
			--span: var(--span-1);
			--mode: var(--mode-1);
			--turn: var(--turn-1);
			--reach: var(--reach-1);
		}

		.chart-area [data-tier='2'] {
			display: none;
		}
	}

	@container chart (width < 20em) {
		.vertical .category-axis {
			--span: var(--span-0);
			--mode: var(--mode-0);
			--turn: var(--turn-0);
			--reach: var(--reach-0);
		}

		.chart-area [data-tier='1'] {
			display: none;
		}
	}
</style>
