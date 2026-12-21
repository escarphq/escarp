<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		title: string;
		description?: string;
		heading?: HTMLHeadingElement;
		children: Snippet;
	}

	let { title, description, heading = $bindable(), children }: Props = $props();

	const headingId = $props.id();
</script>

<section aria-labelledby={headingId}>
	<header>
		<h3 id={headingId} bind:this={heading} tabindex="-1">{title}</h3>
		{#if description}
			<p>{description}</p>
		{/if}
	</header>
	{@render children()}
</section>

<style>
	section {
		display: grid;
		gap: var(--space-4);
		padding-block-start: var(--space-5);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	section > :global(*) {
		min-inline-size: 0;
	}

	header {
		display: grid;
		gap: var(--space-1);
	}

	h3 {
		justify-self: start;
		font-size: var(--font-size-lg);
		overflow-wrap: anywhere;
	}

	p {
		max-inline-size: var(--measure-reading);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
