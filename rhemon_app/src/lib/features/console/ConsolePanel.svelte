<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		title: string;
		description?: string;
		actions?: Snippet;
		heading?: HTMLHeadingElement;
		children: Snippet;
	}

	let { title, description, actions, heading = $bindable(), children }: Props = $props();

	const headingId = $props.id();
</script>

<section class="panel" aria-labelledby={headingId}>
	<header>
		<div class="heading">
			<h2 id={headingId} bind:this={heading} tabindex="-1">{title}</h2>
			{#if description}
				<p>{description}</p>
			{/if}
		</div>
		{#if actions}
			<div class="actions">{@render actions()}</div>
		{/if}
	</header>
	{@render children()}
</section>

<style>
	.panel {
		display: grid;
		gap: var(--space-5);
		align-content: start;
	}

	.panel > :global(*) {
		min-inline-size: 0;
	}

	header {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-start;
		justify-content: space-between;
		gap: var(--space-3) var(--space-5);
	}

	.heading {
		display: grid;
		flex: 1 1 var(--size-drawer);
		gap: var(--space-1);
		min-inline-size: 0;
	}

	h2 {
		font-size: var(--font-size-xl);
		overflow-wrap: anywhere;
	}

	p {
		max-inline-size: var(--measure-reading);
		color: var(--color-text-muted);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}
</style>
