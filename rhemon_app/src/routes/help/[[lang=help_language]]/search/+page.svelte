<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import PageHeading from '#lib/components/encyclopedia/PageHeading.svelte';
	import HelpColumns from '#lib/features/help/HelpColumns.svelte';
	import HelpEntryList from '#lib/features/help/HelpEntryList.svelte';
	import HelpNavigation from '#lib/features/help/HelpNavigation.svelte';
	import HelpPage from '#lib/features/help/HelpPage.svelte';
	import { resolveHelpHomePath, resolveHelpSearchPath } from '#lib/features/help/links.ts';
	import SearchForm from '#lib/features/search/SearchForm.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

{#snippet navigation()}
	<HelpNavigation topics={data.topics} />
{/snippet}

<HelpPage
	title={data.query ? m.search_page_title({ query: data.query }) : m.search_title()}
	indexable={false}
>
	<HelpColumns {navigation}>
		<div class="search-page">
			<PageHeading title={m.help_search()} />
			<SearchForm
				variant="prominent"
				action={resolveHelpSearchPath()}
				label={m.help_search()}
				value={data.query}
			/>
			{#if data.results.length > 0}
				<div class="results">
					<h2>{m.help_search_results({ count: data.results.length, query: data.query })}</h2>
					<HelpEntryList entries={data.results} showCategory />
				</div>
			{:else}
				<div class="results">
					{#if data.query}
						<h2>{m.search_no_results({ query: data.query })}</h2>
					{/if}
					<p>{data.query ? m.help_search_hint() : m.help_search_empty()}</p>
					<p><a href={resolveHelpHomePath()}>{m.help_search_browse()}</a></p>
				</div>
			{/if}
		</div>
	</HelpColumns>
</HelpPage>

<style>
	.search-page {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-5);
		max-inline-size: var(--measure-reading);
	}

	.search-page :global(h1) {
		hyphens: auto;
	}

	.results {
		display: grid;
		gap: var(--space-2);
		padding-block-start: var(--space-3);
		border-block-start: var(--border-width-thin) solid var(--color-rule);
	}

	h2 {
		font-size: var(--font-size-md);
		overflow-wrap: anywhere;
	}

	p {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
