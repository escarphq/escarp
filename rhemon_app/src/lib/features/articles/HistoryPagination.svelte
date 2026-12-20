<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		label: string;
		children: Snippet;
	}

	let { label, children }: Props = $props();
</script>

<nav aria-label={label}>
	{@render children()}
</nav>

<style>
	nav {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		gap: var(--space-4);
		margin-block-start: var(--space-4);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
	}

	nav > :global(a:last-child) {
		margin-inline-start: auto;
	}
</style>
