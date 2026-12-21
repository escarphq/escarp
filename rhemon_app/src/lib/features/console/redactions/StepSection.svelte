<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		title: string;
		description?: string;
		children: Snippet;
	}

	let { title, description, children }: Props = $props();

	const titleId = $props.id();
</script>

<section aria-labelledby={titleId}>
	<div class="heading">
		<h4 id={titleId}>{title}</h4>
		{#if description}
			<p>{description}</p>
		{/if}
	</div>
	{@render children()}
</section>

<style>
	section {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-3);
	}

	.heading {
		display: grid;
		gap: var(--space-1);
	}

	h4 {
		font-size: var(--font-size-lg);
	}

	p {
		max-inline-size: var(--measure-reading);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
