<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { afterNavigate, invalidateAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { navigating } from '$app/state';
	import PageFrame from '#lib/components/encyclopedia/PageFrame.svelte';
	import PageHeading from '#lib/components/encyclopedia/PageHeading.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { ArticleSearchLoad } from './api.ts';
	import { resolveSearchPath } from './links.ts';
	import SearchForm from './SearchForm.svelte';
	import SearchProblem from './SearchProblem.svelte';
	import SearchResultList from './SearchResultList.svelte';

	interface Props {
		query: string;
		isFirstPage: boolean;
		search: ArticleSearchLoad | null;
	}

	let { query, isFirstPage, search }: Props = $props();

	let retrying = $state(false);

	const searching = $derived(retrying || navigating.to?.route.id === '/search');
	const title = $derived(query ? m.search_page_title({ query }) : m.search_title());

	afterNavigate(({ type, from, to }) => {
		const repeated = type === 'form' && from?.url.href === to?.url.href;
		if (repeated && search?.ok === false) void retrySearch();
	});

	async function retrySearch() {
		retrying = true;
		try {
			await invalidateAll();
		} finally {
			retrying = false;
		}
	}
</script>

<svelte:head>
	<meta name="robots" content="noindex" />
</svelte:head>

<PageFrame {title}>
	<div class="search-page">
		<PageHeading title={m.search_title()} />
		<SearchForm variant="prominent" value={query} />
		<p class="visually-hidden" role="status">{searching ? m.search_pending() : ''}</p>
		<section class={{ searching }} aria-label={m.search_results()} aria-busy={searching}>
			{#if search === null}
				<p>{m.search_intro()}</p>
				<p><a href={resolve('/articles')}>{m.search_browse_recent()}</a></p>
			{:else if !search.ok}
				<SearchProblem failure={search.failure} {query} onretry={retrySearch} />
			{:else}
				{@const { articles, nextCursor } = search.page}
				{#if articles.length > 0}
					<h2>
						{isFirstPage ? m.search_results_for({ query }) : m.search_more_results_for({ query })}
					</h2>
					<SearchResultList results={articles} />
				{:else if isFirstPage}
					<h2>{m.search_no_results({ query })}</h2>
					<p>
						{m.search_no_results_hint()}
					</p>
					<p><a href={resolve('/articles')}>{m.search_browse_recent()}</a></p>
				{:else}
					<h2>{m.search_no_further_results({ query })}</h2>
				{/if}
				{#if !isFirstPage || nextCursor !== null}
					<nav aria-label={m.search_pages()}>
						{#if !isFirstPage}
							<a href={resolveSearchPath(query)}>{m.common_first_page()}</a>
						{/if}
						{#if nextCursor !== null}
							<a class="next" href={resolveSearchPath(query, nextCursor)}>{m.common_next_page()}</a>
						{/if}
					</nav>
				{/if}
			{/if}
		</section>
	</div>
</PageFrame>

<style>
	.search-page {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-4);
	}

	.search-page > :global(.search-form) {
		max-inline-size: calc(var(--measure-reading) + var(--space-8));
	}

	section {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-3);
		padding-block-start: var(--space-2);
		border-block-start: var(--border-width-thin) solid var(--color-rule);
		transition: opacity var(--duration-fast) var(--easing-standard);
	}

	.searching {
		opacity: 0.6;
		transition-delay: var(--duration-slow);
	}

	h2 {
		font-size: var(--font-size-section);
		overflow-wrap: anywhere;
	}

	p {
		max-inline-size: var(--measure-reading);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	nav {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-4);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
	}

	.next {
		margin-inline-start: auto;
	}
</style>
