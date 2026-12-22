<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PageFrame from '#lib/components/encyclopedia/PageFrame.svelte';
	import PageHeading from '#lib/components/encyclopedia/PageHeading.svelte';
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
	const message = $derived.by(() => {
		if (unavailable) return m.article_unavailable_text();
		if (!notFound) return m.error_page_generic_text();
		if (page.route.id === REVISION_ROUTE) return m.revision_not_found_text();
		if (page.route.id === COMPARISON_ROUTE) return m.comparison_not_found_text();
		if (page.route.id === HISTORY_ROUTE) return m.revision_history_not_found();
		if (page.route.id === LANGUAGE_HISTORY_ROUTE) return m.language_history_not_found();
		return m.article_not_found_text();
	});
</script>

<svelte:head>
	<meta name="robots" content="noindex" />
</svelte:head>

<PageFrame title={heading}>
	<div class="problem">
		<PageHeading title={heading} lead={message} />
		<p class="links">
			{#if unavailable}
				<RetryButton />
			{/if}
			{#if notFound && page.params.slug && page.route.id !== null && page.route.id !== ARTICLE_ROUTE}
				<a href={resolveArticlePath({ ...page.params, slug: page.params.slug })}>
					{m.article_go_to()}
				</a>
			{/if}
			<a href={resolve('/')}>{m.common_go_home()}</a>
			<a href={resolve('/search')}>{m.common_search_site()}</a>
		</p>
	</div>
</PageFrame>

<style>
	.problem {
		display: grid;
		gap: var(--space-4);
		max-inline-size: var(--measure-reading);
	}

	.links {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2) var(--space-5);
		font-size: var(--font-size-sm);
	}
</style>
