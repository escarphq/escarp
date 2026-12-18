<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		title: string;
		actions?: Snippet;
		children: Snippet;
	}

	let { title, actions, children }: Props = $props();

	const headingId = $props.id();
</script>

<section class="panel" aria-labelledby={headingId}>
	<header class="panel-header">
		<h2 id={headingId}>{title}</h2>
		{#if actions}
			<div class="actions">{@render actions()}</div>
		{/if}
	</header>
	<div class="panel-body">
		{@render children()}
	</div>
</section>

<style>
	.panel {
		display: grid;
		grid-template-rows: auto minmax(0, 1fr);
		min-block-size: 0;
	}

	.panel-header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
		min-block-size: var(--size-control);
		padding-inline: var(--space-4) var(--space-2);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	h2 {
		color: var(--color-text-muted);
		font-size: var(--font-size-xs);
		font-weight: var(--font-weight-semibold);
		letter-spacing: var(--studio-label-tracking);
		text-transform: uppercase;
	}

	.actions {
		display: flex;
		gap: var(--space-1);
	}

	.panel-body {
		position: relative;
		overflow: auto;
		padding-block: var(--space-2);
	}
</style>
