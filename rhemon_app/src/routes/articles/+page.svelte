<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page as currentPage } from '$app/state';
	import PageFrame from '#lib/components/encyclopedia/PageFrame.svelte';
	import PageHeading from '#lib/components/encyclopedia/PageHeading.svelte';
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

<PageFrame title={m.articles_recent_title()}>
	<div class="articles-page">
		<PageHeading title={m.articles_recent_title()} lead={m.articles_recent_lead()} />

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
</PageFrame>

<style>
	.articles-page {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-4);
	}

	.list {
		border-block-start: var(--border-width-thin) solid var(--color-rule);
	}

	.empty {
		color: var(--color-text-muted);
	}

	.pagination {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2) var(--space-5);
		padding-block-start: var(--space-3);
		border-block-start: var(--border-width-thin) solid var(--color-border);
		font-size: var(--font-size-sm);
	}
</style>
