<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Attachment } from 'svelte/attachments';
	import { resolveColor } from '#lib/features/documents/colors.ts';
	import { hasInlineContent } from '#lib/features/documents/content.ts';
	import {
		resolveCellAlign,
		resolveCellVerticalAlign,
		resolveColumnShares,
		resolveTableGrid,
		resolveTableLines,
		type PlacedCell
	} from '#lib/features/documents/tables.ts';
	import type { TableNode } from '#lib/features/documents/types.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { NodeProps } from '../context.ts';
	import Frame from '../Frame.svelte';
	import InlineContent from '../InlineContent.svelte';
	import { formatReadableText } from '../readable-color.ts';
	import { describeTableStructure, findHeaderScope } from '../table-structure.ts';

	let { id, node, context }: NodeProps<TableNode> = $props();

	const captionId = $props.id();

	let scrollable = $state(false);

	const grid = $derived(resolveTableGrid(node));
	const structure = $derived(describeTableStructure(grid));
	const shares = $derived(resolveColumnShares(node.columns, grid.columnCount));
	const lines = $derived(resolveTableLines(node.lines));
	const hasCaption = $derived(hasInlineContent(node.caption));

	const trackOverflow: Attachment<HTMLElement> = (region) => {
		const observer = new ResizeObserver(() => {
			scrollable = region.scrollWidth > region.clientWidth;
		});
		observer.observe(region);
		if (region.firstElementChild) observer.observe(region.firstElementChild);
		return () => observer.disconnect();
	};

	function formatTextColor(fill: string | undefined): string | undefined {
		if (fill === undefined) return undefined;
		return formatReadableText([node.style?.background?.color, fill], node.style?.typography?.color);
	}
</script>

{#snippet tableCell(placed: PlacedCell)}
	{@const { cell, row, column, rowspan, colspan } = placed}
	{@const scope = findHeaderScope(grid, structure, placed)}
	{@const labelled = scope !== undefined && hasInlineContent(cell.content)}
	{@const align = resolveCellAlign(cell.align)}
	{@const fill = resolveColor(cell.fill)}
	<svelte:element
		this={labelled ? 'th' : 'td'}
		class={[
			'cell',
			resolveCellVerticalAlign(cell.valign),
			{
				'header-row': row < grid.headerRows,
				'header-column': row >= grid.headerRows && column < grid.headerColumns,
				'below-header': grid.headerRows > 0 && row === grid.headerRows,
				first: row === 0,
				last: row + rowspan === grid.rowCount,
				start: column === 0,
				end: column + colspan === grid.columnCount,
				numeric: align === 'end',
				filled: fill !== undefined
			}
		]}
		scope={labelled ? scope : undefined}
		colspan={colspan > 1 ? colspan : undefined}
		rowspan={rowspan > 1 ? rowspan : undefined}
		data-cell-id={typeof cell.id === 'string' ? cell.id : undefined}
		style:text-align={align}
		style:--cell-fill={fill}
		style:--cell-text={formatTextColor(fill)}
	>
		<div class="content"><InlineContent content={cell.content} {context} /></div>
	</svelte:element>
{/snippet}

<Frame {id} {node} {context} kind="block">
	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div
		class="table-region"
		role={scrollable ? 'region' : undefined}
		aria-labelledby={scrollable && hasCaption ? captionId : undefined}
		aria-label={scrollable && !hasCaption ? m.reader_table() : undefined}
		tabindex={scrollable ? 0 : undefined}
		{@attach trackOverflow}
	>
		<table
			class={['table', `lines-${lines.show}`]}
			style:--table-columns={grid.columnCount}
			style:--table-line-color={lines.color}
			style:--table-line-width={lines.width}
		>
			{#if hasCaption}
				<caption>
					<span id={captionId} class="caption">
						<InlineContent content={node.caption} {context} />
					</span>
				</caption>
			{/if}
			{#each structure.columnGroups as group (group.start)}
				<colgroup>
					{#each shares.slice(group.start, group.end) as share, index (index)}
						<col style:inline-size="{share}%" />
					{/each}
				</colgroup>
			{/each}
			{#each structure.rowGroups as group (group.start)}
				<svelte:element this={group.header ? 'thead' : 'tbody'}>
					{#each group.rows as cells, rowIndex (rowIndex)}
						<tr>
							{#each cells as placed, cellIndex (cellIndex)}
								{@render tableCell(placed)}
							{/each}
						</tr>
					{/each}
				</svelte:element>
			{/each}
		</table>
	</div>
</Frame>

<style>
	.table-region {
		display: grid;
		grid-template-columns: 100%;
		overflow-x: auto;
		color: var(--type-color, inherit);
		font-family: var(--type-font, var(--font-family-sans));
		font-size: var(
			--type-size,
			max(var(--font-size-xs), calc(var(--font-size-sm) * var(--canvas-scale, 1)))
		);
		font-weight: var(--type-weight, inherit);
		line-height: var(--type-line-height, var(--line-height-normal));
		letter-spacing: var(--type-letter-spacing, inherit);
	}

	.table {
		--table-line: max(
			var(--border-width-thin),
			calc(var(--table-line-width, 1) * var(--canvas-unit, 1px))
		);
		--table-line-paint: var(--color-border);
		--table-header-paint: var(--color-control-border);

		inline-size: 100%;
		min-inline-size: calc(var(--table-columns) * var(--table-column-min, 6em));
		table-layout: fixed;
		border-collapse: separate;
		border-spacing: 0;
		text-align: var(--type-align, start);
	}

	:global(.designed) .table {
		--table-line-paint: var(--table-line-color, var(--color-border));
		--table-header-paint: var(--table-line-color, var(--color-control-border));
	}

	caption {
		padding-block-end: 0.5em;
		text-align: start;
	}

	.caption {
		position: sticky;
		inset-inline-start: 0;
		display: block;
		inline-size: fit-content;
		max-inline-size: min(100%, var(--table-visible-size, 100cqi));
		font-weight: var(--font-weight-medium);
		line-height: var(--line-height-snug);
	}

	.cell {
		padding: 0.5em 0.75em;
		border: 0 solid var(--table-line-paint);
		font-weight: inherit;
		text-align: inherit;
		vertical-align: top;
		overflow-wrap: break-word;
	}

	.middle {
		vertical-align: middle;
	}

	.bottom {
		vertical-align: bottom;
	}

	.numeric {
		font-variant-numeric: tabular-nums;
	}

	.content {
		min-block-size: 1lh;
	}

	.header-row,
	.header-column {
		font-weight: max(var(--type-weight, var(--font-weight-regular)), var(--font-weight-semibold));
	}

	.header-row {
		background-color: color-mix(in oklab, currentColor 5%, transparent);
	}

	:global(.designed) .filled {
		background-color: var(--cell-fill);
		color: var(--cell-text);
	}

	:global(.designed) .filled :global(:is(a, .removed)) {
		color: inherit;
	}

	.lines-all .cell {
		border-block-start-width: var(--table-line);
		border-inline-start-width: var(--table-line);
	}

	.lines-rows .cell,
	.lines-outline .first {
		border-block-start-width: var(--table-line);
	}

	:is(.lines-all, .lines-rows, .lines-outline) .last {
		border-block-end-width: var(--table-line);
	}

	.lines-outline .start {
		border-inline-start-width: var(--table-line);
	}

	:is(.lines-all, .lines-outline) .end {
		border-inline-end-width: var(--table-line);
	}

	.below-header {
		border-block-start-color: var(--table-header-paint);
	}
</style>
