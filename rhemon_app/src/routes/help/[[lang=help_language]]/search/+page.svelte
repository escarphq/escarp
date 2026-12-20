<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import HelpEntryList from '#lib/features/help/HelpEntryList.svelte';
	import HelpPage from '#lib/features/help/HelpPage.svelte';
	import { resolveHelpHomePath, resolveHelpSearchPath } from '#lib/features/help/links.ts';
	import SearchForm from '#lib/features/search/SearchForm.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<HelpPage
	title={data.query ? m.search_page_title({ query: data.query }) : m.search_title()}
	indexable={false}
>
	<div class="search-page">
		<h1>{m.help_search()}</h1>
		<SearchForm
			variant="prominent"
			action={resolveHelpSearchPath()}
			label={m.help_search()}
			value={data.query}
		/>
		{#if data.results.length > 0}
			<h2>{m.help_search_results({ count: data.results.length, query: data.query })}</h2>
			<HelpEntryList entries={data.results} showCategory />
		{:else}
			{#if data.query}
				<h2>{m.search_no_results({ query: data.query })}</h2>
			{/if}
			<p>{data.query ? m.help_search_hint() : m.help_search_empty()}</p>
			<p><a href={resolveHelpHomePath()}>{m.help_search_browse()}</a></p>
		{/if}
	</div>
</HelpPage>

<style>
	.search-page {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-4);
		max-inline-size: var(--size-settings-content);
	}

	h1 {
		font-size: var(--font-size-2xl);
		overflow-wrap: anywhere;
		hyphens: auto;
	}

	h2 {
		margin-block-start: var(--space-3);
		font-size: var(--font-size-md);
		overflow-wrap: anywhere;
	}

	p {
		color: var(--color-text-muted);
	}
</style>
