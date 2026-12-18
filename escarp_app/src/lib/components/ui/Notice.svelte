<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { Info } from '@lucide/svelte';
	import type { Snippet } from 'svelte';

	interface Props {
		title: string;
		children?: Snippet;
	}

	let { title, children }: Props = $props();
</script>

<div class="notice" role="note">
	<Info class="notice-icon" aria-hidden="true" />
	<div class="notice-body">
		<p class="notice-title">{title}</p>
		{#if children}
			<div class="notice-text">{@render children()}</div>
		{/if}
	</div>
</div>

<style>
	.notice {
		display: flex;
		gap: var(--space-3);
		padding: var(--space-3) var(--space-4);
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface-muted);
		font-size: var(--font-size-sm);
	}

	.notice :global(.notice-icon) {
		flex-shrink: 0;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		margin-block-start: calc((1lh - var(--size-icon)) / 2);
		color: var(--color-accent);
	}

	.notice-body {
		display: grid;
		gap: var(--space-1);
	}

	.notice-title {
		font-weight: var(--font-weight-semibold);
	}

	.notice-text {
		color: var(--color-text-muted);
	}
</style>
