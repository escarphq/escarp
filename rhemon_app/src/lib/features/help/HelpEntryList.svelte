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

<ul>
	{#each entries as entry (`${entry.kind}/${entry.slug}`)}
		<li>
			<p class="title"><HelpEntryLink {entry} /></p>
			<p class="summary">{entry.summary}</p>
			{#if showCategory}
				<p class="category">{HELP_CATEGORIES[entry.category].title()}</p>
			{/if}
		</li>
	{/each}
</ul>

<style>
	ul {
		padding: 0;
		border-block-start: var(--border-width-thin) solid var(--color-border);
		list-style: none;
	}

	li {
		display: grid;
		gap: var(--space-1);
		padding-block: var(--space-4);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	.title {
		font-size: var(--font-size-lg);
		font-weight: var(--font-weight-medium);
		line-height: var(--line-height-snug);
	}

	.summary {
		color: var(--color-text-muted);
	}

	.category {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
