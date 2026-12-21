<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { formatCitation } from '#lib/features/reader/citation-style.ts';
	import CitationText from '#lib/features/reader/CitationText.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import ActionLabel from './ActionLabel.svelte';
	import type { Change } from './api.ts';
	import BeforeAfter from './BeforeAfter.svelte';
	import { readSource, type SourceVersion } from './fragments.ts';
	import { describeElement } from './labels.ts';

	interface Props {
		change: Change;
	}

	let { change }: Props = $props();

	const previous = $derived(readSource(change.before));
	const current = $derived(readSource(change.after));
	const looksUnchanged = $derived(
		previous?.kind === 'citable' &&
			current?.kind === 'citable' &&
			JSON.stringify(formatCitation(previous.item)) === JSON.stringify(formatCitation(current.item))
	);
</script>

{#snippet sourceText(source: SourceVersion | null)}
	<p>
		{#if source?.kind === 'citable'}
			<CitationText item={source.item} />
		{:else if source?.kind === 'redacted'}
			<span class="removed">{m.reader_source_removed()}</span>
		{:else}
			<span class="removed">{m.comparison_not_comparable()}</span>
		{/if}
	</p>
{/snippet}

<li>
	<h4>{describeElement(change)} <ActionLabel {change} /></h4>
	{#if change.truncated}
		<p>{m.comparison_change_too_large()}</p>
	{:else if change.action === 'added'}
		{@render sourceText(current)}
	{:else if change.action === 'removed'}
		{@render sourceText(previous)}
	{:else if looksUnchanged}
		{@render sourceText(current)}
		<p>{m.comparison_source_details()}</p>
	{:else}
		<BeforeAfter>
			{#snippet before()}{@render sourceText(previous)}{/snippet}
			{#snippet after()}{@render sourceText(current)}{/snippet}
		</BeforeAfter>
	{/if}
</li>

<style>
	li {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-2);
		padding-block: var(--space-4);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	h4 {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-1) var(--space-3);
		font-size: var(--font-size-sm);
	}

	p {
		font-size: var(--font-size-sm);
		overflow-wrap: anywhere;
	}

	.removed {
		color: var(--color-text-muted);
		font-style: italic;
	}
</style>
