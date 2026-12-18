<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import RetryButton from '#lib/components/ui/RetryButton.svelte';

	const REVISION_ROUTE = '/articles/[slug]/revisions/[revision]';
	const HISTORY_ROUTE = '/articles/[slug]/history';

	const unavailable = $derived(page.status === 503);
	const notFound = $derived(page.status === 404);
	const heading = $derived.by(() => {
		if (unavailable) return 'Article temporarily unavailable';
		if (!notFound) return 'Something went wrong';
		if (page.route.id === REVISION_ROUTE) return 'Revision not found';
		if (page.route.id === HISTORY_ROUTE) return 'Page not found';
		return 'Article not found';
	});
</script>

<svelte:head>
	<meta name="robots" content="noindex" />
</svelte:head>

<PageLayout width="reading" title={heading}>
	<h1>{heading}</h1>
	<p>
		{#if unavailable}
			Escarp could not load this article right now. Try again in a moment.
		{:else if notFound && page.route.id === REVISION_ROUTE}
			This article has no revision with this address.
		{:else if notFound && page.route.id === HISTORY_ROUTE}
			This page of the revision history does not exist.
		{:else if notFound}
			Escarp has no article at this address. It may have been moved, or it has not been written yet.
		{:else}
			An unexpected error occurred. Try again in a moment.
		{/if}
	</p>
	<p class="links">
		{#if unavailable}
			<RetryButton />
		{/if}
		{#if notFound && page.params.slug && page.route.id !== null && page.route.id !== '/articles/[slug]'}
			<a href={resolve('/articles/[slug]', { slug: page.params.slug })}>Go to the article</a>
		{/if}
		<a href={resolve('/search')}>Search Escarp</a>
		<a href={resolve('/')}>Go to the homepage</a>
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
