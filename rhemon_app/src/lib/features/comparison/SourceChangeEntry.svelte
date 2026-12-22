<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { formatCitation } from '#lib/features/reader/citation-style.ts';
	import CitationText from '#lib/features/reader/CitationText.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { Change } from './api.ts';
	import BeforeAfter from './BeforeAfter.svelte';
	import ChangeRow from './ChangeRow.svelte';
	import { readSource, type SourceVersion } from './fragments.ts';
	import WholeElement from './WholeElement.svelte';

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

<ChangeRow changes={[change]}>
	{#if change.truncated}
		<p class="note">{m.comparison_change_too_large()}</p>
	{:else if change.action === 'added'}
		<WholeElement action="added">{@render sourceText(current)}</WholeElement>
	{:else if change.action === 'removed'}
		<WholeElement action="removed">{@render sourceText(previous)}</WholeElement>
	{:else if looksUnchanged}
		{@render sourceText(current)}
		<p class="note">{m.comparison_source_details()}</p>
	{:else}
		<BeforeAfter>
			{#snippet before()}{@render sourceText(previous)}{/snippet}
			{#snippet after()}{@render sourceText(current)}{/snippet}
		</BeforeAfter>
	{/if}
</ChangeRow>

<style>
	p {
		font-size: var(--font-size-sm);
		overflow-wrap: anywhere;
	}

	.note {
		color: var(--color-text-muted);
	}

	.removed {
		color: var(--color-text-muted);
		font-style: italic;
	}
</style>
