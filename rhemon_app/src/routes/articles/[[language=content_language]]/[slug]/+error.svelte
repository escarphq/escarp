<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import RetryButton from '#lib/components/ui/RetryButton.svelte';
	import { resolveArticlePath } from '#lib/features/articles/address.ts';
	import { m } from '#lib/paraglide/messages.js';

	const ARTICLE_ROUTE = '/articles/[[language=content_language]]/[slug]';
	const REVISION_ROUTE = `${ARTICLE_ROUTE}/revisions/[revision]`;
	const COMPARISON_ROUTE = `${ARTICLE_ROUTE}/compare`;
	const HISTORY_ROUTE = `${ARTICLE_ROUTE}/history`;
	const LANGUAGE_HISTORY_ROUTE = `${ARTICLE_ROUTE}/history/language`;

	const unavailable = $derived(page.status === 503);
	const notFound = $derived(page.status === 404);
	const heading = $derived.by(() => {
		if (unavailable) return m.article_unavailable_title();
		if (!notFound) return m.error_page_generic_title();
		if (page.route.id === REVISION_ROUTE) return m.revision_not_found_title();
		if (page.route.id === COMPARISON_ROUTE) return m.comparison_not_found_title();
		if (page.route.id === HISTORY_ROUTE || page.route.id === LANGUAGE_HISTORY_ROUTE) {
			return m.error_page_not_found_title();
		}
		return m.article_not_found_title();
	});
</script>

<svelte:head>
	<meta name="robots" content="noindex" />
</svelte:head>

<PageLayout width="reading" title={heading}>
	<h1>{heading}</h1>
	<p>
		{#if unavailable}
			{m.article_unavailable_text()}
		{:else if notFound && page.route.id === REVISION_ROUTE}
			{m.revision_not_found_text()}
		{:else if notFound && page.route.id === COMPARISON_ROUTE}
			{m.comparison_not_found_text()}
		{:else if notFound && page.route.id === HISTORY_ROUTE}
			{m.revision_history_not_found()}
		{:else if notFound && page.route.id === LANGUAGE_HISTORY_ROUTE}
			{m.language_history_not_found()}
		{:else if notFound}
			{m.article_not_found_text()}
		{:else}
			{m.error_page_generic_text()}
		{/if}
	</p>
	<p class="links">
		{#if unavailable}
			<RetryButton />
		{/if}
		{#if notFound && page.params.slug && page.route.id !== null && page.route.id !== ARTICLE_ROUTE}
			<a href={resolveArticlePath({ ...page.params, slug: page.params.slug })}>
				{m.article_go_to()}
			</a>
		{/if}
		<a href={resolve('/search')}>{m.common_search_site()}</a>
		<a href={resolve('/')}>{m.common_go_home()}</a>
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
