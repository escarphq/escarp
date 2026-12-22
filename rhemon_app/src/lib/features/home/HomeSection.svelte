<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import RetryButton from '#lib/components/ui/RetryButton.svelte';
	import { invalidateAll } from '$app/navigation';

	interface Props {
		id: string;
		title: string;
		problem?: string;
		moreHref?: string;
		moreLabel?: string;
		quiet?: boolean;
		children?: Snippet;
	}

	let { id, title, problem, moreHref, moreLabel, quiet = false, children }: Props = $props();

	const headingId = $derived(`${id}-heading`);

	function reload() {
		void invalidateAll();
	}
</script>

<section {id} class={['home-section', { quiet }]} aria-labelledby={headingId}>
	<h2 id={headingId}>{title}</h2>
	{#if problem}
		<p class="state">
			{problem}
			<RetryButton onretry={reload} />
		</p>
	{:else}
		{@render children?.()}
	{/if}
	{#if moreHref}
		<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
		<p class="more"><a href={moreHref}>{moreLabel}</a></p>
	{/if}
</section>

<style>
	.home-section {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-2);
		align-content: start;
		padding-block-start: var(--space-3);
		border-block-start: var(--border-width-thin) solid var(--color-rule);
	}

	.quiet {
		border-block-start-color: var(--color-border);
	}

	h2 {
		font-size: var(--font-size-section);
	}

	.home-section :global(.state) {
		max-inline-size: var(--measure-reading);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.more {
		font-size: var(--font-size-sm);
	}

	.more a {
		display: inline-block;
		padding-block: var(--space-1);
	}
</style>
