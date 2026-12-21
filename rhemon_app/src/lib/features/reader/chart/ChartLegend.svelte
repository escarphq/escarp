<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { ChartKind } from '#lib/features/documents/types.ts';
	import SeriesKey from './SeriesKey.svelte';

	export interface LegendEntry {
		index: number;
		label: string;
		detail?: string;
	}

	interface Props {
		scope: string;
		kind: ChartKind;
		entries: readonly LegendEntry[];
	}

	let { scope, kind, entries }: Props = $props();
</script>

<ul class="legend" aria-hidden="true">
	{#each entries as { index, label, detail } (index)}
		<li>
			<SeriesKey {scope} {index} {kind} />
			<span dir="auto">{label}</span>
			{#if detail}
				<span class="detail">{detail}</span>
			{/if}
		</li>
	{/each}
</ul>

<style>
	.legend {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1) var(--space-4);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: flex;
		align-items: baseline;
		gap: 0.5em;
		min-inline-size: 0;
		overflow-wrap: anywhere;
	}

	li > :global(.key) {
		align-self: center;
	}

	.detail {
		color: var(--color-text-muted);
	}
</style>
