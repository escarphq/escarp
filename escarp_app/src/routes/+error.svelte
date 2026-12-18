<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import RetryButton from '#lib/components/ui/RetryButton.svelte';

	const notFound = $derived(page.status === 404);
	const unavailable = $derived(page.status === 503);
	const heading = $derived(
		notFound ? 'Page not found' : unavailable ? 'Temporarily unavailable' : 'Something went wrong'
	);
</script>

<svelte:head>
	<meta name="robots" content="noindex" />
</svelte:head>

<PageLayout width="reading" title={heading}>
	<h1>{heading}</h1>
	<p>
		{#if notFound}
			This page does not exist or may have been moved. Check the address or try searching instead.
		{:else if unavailable}
			Escarp could not load this page right now. Try again in a moment.
		{:else}
			An unexpected error occurred. Try again in a moment.
		{/if}
	</p>
	<p class="links">
		{#if unavailable}
			<RetryButton />
		{/if}
		<a href={resolve('/')}>Go to the homepage</a>
		<a href={resolve('/search')}>Search Escarp</a>
	</p>
</PageLayout>

<style>
	h1 {
		margin-block-end: var(--space-3);
		font-size: var(--font-size-2xl);
	}

	p {
		color: var(--color-text-muted);
		line-height: var(--line-height-reading);
	}

	.links {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-4);
		margin-block-start: var(--space-4);
	}
</style>
