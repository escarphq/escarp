<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		id: string;
		title: string;
		children: Snippet;
	}

	let { id, title, children }: Props = $props();

	const headingId = $derived(`${id}-heading`);
</script>

<section {id} class="home-section" aria-labelledby={headingId}>
	<h2 id={headingId}>{title}</h2>
	{@render children()}
</section>

<style>
	.home-section {
		display: grid;
		gap: var(--space-4);
		align-content: start;
		padding-block-start: var(--space-3);
		border-block-start: var(--border-width-thin) solid var(--color-border);
		scroll-margin-block-start: var(--space-5);
	}

	h2 {
		font-size: var(--font-size-xl);
	}
</style>
