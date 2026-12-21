<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import type { ChartKind } from '#lib/features/documents/types.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import SeriesKey from './SeriesKey.svelte';

	export interface ReadoutEntry {
		index: number;
		label: string;
		value: string;
	}

	interface Props {
		scope: string;
		kind: ChartKind;
		count: number;
		active: number | undefined;
		position: number;
		describe: (index: number) => { title: string; entries: readonly ReadoutEntry[] };
	}

	const MIDDLE = 50;

	let { scope, kind, count, active = $bindable(), position, describe }: Props = $props();

	let interactive = $state(false);

	const content = $derived(active === undefined ? undefined : describe(active));
	const spoken = $derived.by(() => {
		const { title, entries } = describe(active ?? 0);
		const values = entries.map(({ label, value }) => [label, value].filter(Boolean).join(' '));
		return [title, values.join(', ')].filter(Boolean).join(': ');
	});

	onMount(() => {
		interactive = true;
	});
</script>

{#if interactive}
	<input
		class="probe"
		type="range"
		min={0}
		max={count - 1}
		value={active ?? 0}
		lang={getLocale()}
		aria-label={m.reader_chart_probe()}
		aria-valuetext={spoken}
		oninput={(event) => (active = event.currentTarget.valueAsNumber)}
		onfocus={() => (active ??= 0)}
		onblur={() => (active = undefined)}
	/>
{/if}
{#if content}
	<div
		class={['readout', { flipped: position > MIDDLE }]}
		style:--position="{position}%"
		aria-hidden="true"
	>
		{#if content.title}
			<p class="title" dir="auto">{content.title}</p>
		{/if}
		{#each content.entries as { index, label, value } (index)}
			<p class="entry">
				<SeriesKey {scope} {index} {kind} />
				<strong>{value}</strong>
				<span dir="auto">{label}</span>
			</p>
		{/each}
	</div>
{/if}

<style>
	.probe {
		position: absolute;
		inset-block-end: 0;
		inset-inline: 0;
		inline-size: 100%;
		margin: 0;
		opacity: 0;
		pointer-events: none;
	}

	.readout {
		position: absolute;
		inset-block-start: 0;
		left: calc(var(--position) + 0.75em);
		z-index: 1;
		display: grid;
		gap: var(--space-1);
		inline-size: max-content;
		max-inline-size: min(18em, 60cqi);
		padding: var(--space-2) var(--space-3);
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-sm);
		background-color: var(--color-surface);
		box-shadow: var(--shadow-md);
		color: var(--color-text);
		pointer-events: none;
	}

	.flipped {
		right: calc(100% - var(--position) + 0.75em);
		left: auto;
	}

	.title {
		color: var(--color-text-muted);
		overflow-wrap: anywhere;
	}

	.entry {
		display: flex;
		align-items: center;
		gap: 0.5em;
	}

	.entry strong {
		white-space: nowrap;
	}

	.entry span {
		min-inline-size: 0;
		overflow: hidden;
		color: var(--color-text-muted);
		text-overflow: ellipsis;
		white-space: nowrap;
	}
</style>
