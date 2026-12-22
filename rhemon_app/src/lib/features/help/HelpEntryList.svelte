<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { HELP_CATEGORIES } from './categories.ts';
	import HelpEntryLink from './HelpEntryLink.svelte';
	import type { HelpEntry } from './types.ts';

	interface Props {
		entries: HelpEntry[];
		showCategory?: boolean;
	}

	let { entries, showCategory = false }: Props = $props();
</script>

<ul class="help-entry-list">
	{#each entries as entry (`${entry.kind}/${entry.slug}`)}
		<li>
			<p class="title"><HelpEntryLink {entry} /></p>
			{#if entry.summary}
				<p class="summary">{entry.summary}</p>
			{/if}
			{#if showCategory}
				<p class="category">{HELP_CATEGORIES[entry.category].title()}</p>
			{/if}
		</li>
	{/each}
</ul>

<style>
	.help-entry-list {
		max-inline-size: var(--measure-reading);
		padding: 0;
		list-style: none;
	}

	li {
		display: grid;
		gap: var(--space-1);
		padding-block: var(--space-3);
	}

	li + li {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.title {
		font-weight: var(--font-weight-semibold);
		line-height: var(--line-height-snug);
	}

	.summary {
		font-size: var(--font-size-sm);
	}

	.category {
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
	}
</style>
