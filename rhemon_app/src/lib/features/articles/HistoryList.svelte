<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts" generics="Entry extends { id: string }">
	import type { Snippet } from 'svelte';

	interface Props {
		entries: readonly Entry[];
		entry: Snippet<[Entry]>;
		emptyText: string;
	}

	let { entries, entry, emptyText }: Props = $props();
</script>

{#if entries.length === 0}
	<p>{emptyText}</p>
{:else}
	<ol>
		{#each entries as item (item.id)}
			<li>{@render entry(item)}</li>
		{/each}
	</ol>
{/if}

<style>
	p {
		color: var(--color-text-muted);
	}

	ol {
		margin: 0;
		padding: 0;
		list-style: none;
		border-block-start: var(--border-width-thin) solid var(--color-rule);
	}

	li {
		display: grid;
		gap: var(--space-1);
		padding-block: var(--space-2);
	}

	li + li {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}
</style>
