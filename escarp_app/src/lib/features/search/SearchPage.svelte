<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { afterNavigate, invalidateAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { navigating } from '$app/state';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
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
	const title = $derived(query ? `${query} – Search` : 'Search');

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

<PageLayout width="reading" {title}>
	<div class="search-page">
		<h1>Search</h1>
		<SearchForm variant="prominent" value={query} />
		<p class="visually-hidden" role="status">{searching ? 'Searching…' : ''}</p>
		<section class={{ searching }} aria-label="Search results" aria-busy={searching}>
			{#if search === null}
				<p>Enter one or more words to search the titles and text of all published articles.</p>
				<p><a href={resolve('/articles')}>Browse recently updated articles</a></p>
			{:else if !search.ok}
				<SearchProblem failure={search.failure} {query} onretry={retrySearch} />
			{:else}
				{@const { articles, nextCursor } = search.page}
				{#if articles.length > 0}
					<h2>{isFirstPage ? 'Results for' : 'More results for'} “{query}”</h2>
					<SearchResultList results={articles} />
				{:else if isFirstPage}
					<h2>No results for “{query}”</h2>
					<p>
						An article has to contain every word you enter. Check the spelling, or try fewer or more
						general words.
					</p>
					<p><a href={resolve('/articles')}>Browse recently updated articles</a></p>
				{:else}
					<h2>No further results for “{query}”</h2>
				{/if}
				{#if !isFirstPage || nextCursor !== null}
					<nav aria-label="Pages of results">
						{#if !isFirstPage}
							<a href={resolveSearchPath(query)}>First page</a>
						{/if}
						{#if nextCursor !== null}
							<a class="next" href={resolveSearchPath(query, nextCursor)}>Next page</a>
						{/if}
					</nav>
				{/if}
			{/if}
		</section>
	</div>
</PageLayout>

<style>
	.search-page,
	section {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-4);
	}

	section {
		margin-block-start: var(--space-3);
		transition: opacity var(--duration-fast) var(--easing-standard);
	}

	.searching {
		opacity: 0.6;
		transition-delay: var(--duration-slow);
	}

	h1 {
		font-size: var(--font-size-2xl);
	}

	h2 {
		font-size: var(--font-size-lg);
		overflow-wrap: anywhere;
	}

	p {
		color: var(--color-text-muted);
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
