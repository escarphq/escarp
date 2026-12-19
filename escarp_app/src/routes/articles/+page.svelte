<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page as currentPage } from '$app/state';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import ArticleList from '#lib/features/articles/ArticleList.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<svelte:head>
	<meta name="description" content={m.articles_recent_description()} />
	<link rel="canonical" href={new URL(resolve('/articles'), currentPage.url.origin).href} />
	{#if !data.isFirstPage}
		<meta name="robots" content="noindex" />
	{/if}
</svelte:head>

<PageLayout title={m.articles_recent_title()}>
	<div class="articles-page">
		<header>
			<h1>{m.articles_recent_title()}</h1>
			<p>{m.articles_recent_lead()}</p>
		</header>

		{#if data.page.articles.length > 0}
			<div class="list">
				<ArticleList articles={data.page.articles} />
			</div>
		{:else if data.isFirstPage}
			<p class="empty">{m.articles_empty()}</p>
		{:else}
			<p class="empty">{m.articles_no_more()}</p>
		{/if}

		{#if !data.isFirstPage || data.page.nextCursor !== null}
			<nav class="pagination" aria-label={m.articles_pages()}>
				{#if !data.isFirstPage}
					<a href={resolve('/articles')}>{m.common_first_page()}</a>
				{/if}
				{#if data.page.nextCursor !== null}
					<a href={resolve(`/articles?cursor=${encodeURIComponent(data.page.nextCursor)}`)}>
						{m.common_next_page()}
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
