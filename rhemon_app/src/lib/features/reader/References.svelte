<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import {
		findCitableSource,
		isRedactedSource,
		listUncitedSources
	} from '#lib/features/documents/citations.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { RenderContext } from './context.ts';
	import CitationText from './CitationText.svelte';

	interface Props {
		context: RenderContext;
		referencesId: string;
		furtherReadingId: string;
	}

	let { context, referencesId, furtherReadingId }: Props = $props();

	const citedSourceIds = $derived([...context.citationNumbers.keys()]);
	const uncitedSourceIds = $derived(listUncitedSources(context.document, context.citationNumbers));
</script>

{#snippet sourceText(sourceId: string)}
	{#if isRedactedSource(context.document, sourceId)}
		<span class="removed">{m.reader_source_removed()}</span>
	{:else}
		<CitationText item={findCitableSource(context.document, sourceId)?.csl} />
	{/if}
{/snippet}

{#if citedSourceIds.length > 0}
	<section class="source-list" aria-labelledby={referencesId}>
		<h2 id={referencesId}>{m.reader_references()}</h2>
		<ol>
			{#each citedSourceIds as sourceId (sourceId)}
				<li id="reference-{sourceId}">
					{@render sourceText(sourceId)}
				</li>
			{/each}
		</ol>
	</section>
{/if}

{#if uncitedSourceIds.length > 0}
	<section class="source-list" aria-labelledby={furtherReadingId}>
		<h2 id={furtherReadingId}>{m.reader_further_reading()}</h2>
		<ul>
			{#each uncitedSourceIds as sourceId (sourceId)}
				<li>{@render sourceText(sourceId)}</li>
			{/each}
		</ul>
	</section>
{/if}

<style>
	.removed {
		color: var(--color-text-muted);
		font-style: italic;
	}

	.source-list {
		display: grid;
		gap: var(--space-3);
		margin-block-start: var(--space-6);
	}

	h2 {
		scroll-margin-block-start: var(--space-5);
		padding-block-end: var(--space-2);
		border-block-end: var(--border-width-thin) solid var(--color-border);
		font-size: var(--font-size-xl);
	}

	ol,
	ul {
		display: grid;
		gap: var(--space-2);
		padding-inline-start: var(--space-5);
		font-size: var(--font-size-sm);
	}

	li {
		scroll-margin-block-start: var(--space-5);
	}

	li:target {
		background-color: var(--color-surface-muted);
	}

	li::marker {
		color: var(--color-text-muted);
	}
</style>
