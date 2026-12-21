<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import '#lib/features/studio/studio.css';
	import './editor.css';
	import type { Snippet } from 'svelte';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';

	interface Props {
		title?: string;
		children: Snippet;
	}

	let { title, children }: Props = $props();
</script>

{#snippet content()}
	<div class="studio simple-controls simple-page">{@render children()}</div>
{/snippet}

{#if title === undefined}
	<div class="frame">{@render content()}</div>
{:else}
	<PageLayout {title} width="reading">{@render content()}</PageLayout>
{/if}

<style>
	.frame {
		max-inline-size: calc(var(--measure-reading) + 2 * var(--space-5));
		margin-inline: auto;
		padding: var(--space-6) var(--space-5) var(--space-8);
	}

	.simple-page {
		display: grid;
		justify-items: start;
		gap: var(--space-5);
		font-size: var(--font-size-md);
	}

	.simple-page :global(h1) {
		font-size: var(--font-size-2xl);
	}

	.simple-page :global(section) {
		inline-size: 100%;
	}

	@media (width < 48rem) {
		.frame {
			padding: var(--space-5) var(--space-4) var(--space-7);
		}
	}
</style>
