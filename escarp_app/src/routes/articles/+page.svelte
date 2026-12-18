<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page as currentPage } from '$app/state';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import ArticleList from '#lib/features/articles/ArticleList.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const PAGE_TITLE = 'Recently updated articles';
</script>

<svelte:head>
	<meta name="description" content="Published Escarp articles, most recently updated first." />
	<link rel="canonical" href={new URL(resolve('/articles'), currentPage.url.origin).href} />
	{#if !data.isFirstPage}
		<meta name="robots" content="noindex" />
	{/if}
</svelte:head>

<PageLayout title={PAGE_TITLE}>
	<div class="articles-page">
		<header>
			<h1>{PAGE_TITLE}</h1>
			<p>Published articles, most recently updated first. Dates are shown in UTC.</p>
		</header>

		{#if data.page.articles.length > 0}
			<div class="list">
				<ArticleList articles={data.page.articles} />
			</div>
		{:else if data.isFirstPage}
			<p class="empty">No articles have been published yet.</p>
		{:else}
			<p class="empty">There are no further articles.</p>
		{/if}

		{#if !data.isFirstPage || data.page.nextCursor !== null}
			<nav class="pagination" aria-label="Article list pages">
				{#if !data.isFirstPage}
					<a href={resolve('/articles')}>First page</a>
				{/if}
				{#if data.page.nextCursor !== null}
					<a href={resolve(`/articles?cursor=${encodeURIComponent(data.page.nextCursor)}`)}>
						Next page
					</a>
				{/if}
			</nav>
		{/if}
	</div>
</PageLayout>

<style>
	.articles-page {
		display: grid;
		gap: var(--space-5);
		max-inline-size: var(--measure-reading);
	}

	header {
		display: grid;
		gap: var(--space-1);
	}

	h1 {
		font-size: var(--font-size-title);
		font-weight: var(--font-weight-semibold);
		letter-spacing: var(--letter-spacing-tight);
		line-height: var(--line-height-tight);
	}

	@media (width < 48rem) {
		h1 {
			font-size: var(--font-size-2xl);
		}
	}

	.list {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	header p,
	.empty {
		color: var(--color-text-muted);
	}

	header p {
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
	}

	.pagination {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		gap: var(--space-4);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
	}

	.pagination a:last-child {
		margin-inline-start: auto;
	}
</style>
