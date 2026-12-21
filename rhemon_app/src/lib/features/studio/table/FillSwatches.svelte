<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { tooltip } from '../ui/tooltip.ts';
	import { CELL_FILLS } from './cell-fills.ts';
	import type { TableEditor } from './table-editor.svelte.ts';

	interface Props {
		table: TableEditor;
		onpick?: () => void;
	}

	let { table, onpick }: Props = $props();

	const fills = $derived(new Set(table.cells.map(({ cell }) => cell.fill)));

	function pick(fill: string | undefined) {
		onpick?.();
		table.format({ fill });
	}

	function isCurrent(fill: string | undefined): boolean {
		return fills.size === 1 && fills.has(fill);
	}
</script>

<div class="swatches" role="group" aria-label={m.studio_table_fill()}>
	<button
		type="button"
		class="swatch none"
		aria-label={m.studio_table_fill_none()}
		aria-pressed={isCurrent(undefined)}
		{@attach tooltip({ label: m.studio_table_fill_none() })}
		onclick={() => pick(undefined)}
	></button>
	{#each CELL_FILLS as { color, label } (color)}
		<button
			type="button"
			class="swatch"
			aria-label={label()}
			aria-pressed={isCurrent(color)}
			style:--swatch-fill={color}
			{@attach tooltip({ label: label() })}
			onclick={() => pick(color)}
		></button>
	{/each}
</div>

<style>
	.swatches {
		display: flex;
		flex-wrap: wrap;
		gap: var(--studio-gap-3);
	}

	.swatch {
		inline-size: var(--studio-control-height-sm);
		block-size: var(--studio-control-height-sm);
		border-radius: var(--studio-radius);
		background:
			linear-gradient(var(--swatch-fill, transparent), var(--swatch-fill, transparent)),
			var(--studio-panel);
		box-shadow: inset 0 0 0 1px color-mix(in oklch, var(--studio-text) 20%, transparent);
	}

	.swatch:hover {
		box-shadow: inset 0 0 0 1px var(--studio-text-muted);
	}

	.swatch[aria-pressed='true'] {
		box-shadow: inset 0 0 0 2px var(--studio-accent);
	}

	.none {
		background: linear-gradient(
			to bottom right,
			transparent calc(50% - 1px),
			var(--studio-danger) calc(50% - 1px) calc(50% + 1px),
			transparent calc(50% + 1px)
		);
	}
</style>
