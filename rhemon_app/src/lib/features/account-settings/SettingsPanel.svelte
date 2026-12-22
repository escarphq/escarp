<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		title: string;
		description?: string;
		children: Snippet;
	}

	let { title, description, children }: Props = $props();

	const headingId = $props.id();
</script>

<section class="panel" aria-labelledby={headingId}>
	<header>
		<h2 id={headingId}>{title}</h2>
		{#if description}
			<p>{description}</p>
		{/if}
	</header>
	{@render children()}
</section>

<style>
	.panel {
		display: grid;
		gap: var(--space-5);
		align-content: start;
		padding-block-start: var(--space-2);
		border-block-start: var(--border-width-thin) solid var(--color-rule);
	}

	header {
		display: grid;
		gap: var(--space-1);
	}

	h2 {
		font-size: var(--font-size-section);
		line-height: var(--line-height-snug);
	}

	header p {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
