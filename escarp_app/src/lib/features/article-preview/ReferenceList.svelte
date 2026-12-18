<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { PreviewReference } from './types.ts';

	interface Props {
		references: PreviewReference[];
	}

	let { references }: Props = $props();
</script>

<ol class="reference-list">
	{#each references as reference (reference.id)}
		<li id="reference-{reference.id}">
			{reference.text}
			{#if reference.url}
				<a href={reference.url} rel="external noopener">{new URL(reference.url).hostname}</a>
			{/if}
		</li>
	{/each}
</ol>

<style>
	.reference-list {
		display: grid;
		gap: var(--space-2);
		padding-inline-start: var(--space-5);
		font-family: var(--font-family-sans);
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
