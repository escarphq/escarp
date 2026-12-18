<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import HelpEntryList from '#lib/features/help/HelpEntryList.svelte';
	import HelpPage from '#lib/features/help/HelpPage.svelte';
	import { HELP_MESSAGES } from '#lib/features/help/messages.ts';
	import SearchForm from '#lib/features/search/SearchForm.svelte';
	import type { PageProps } from './$types';

	const MESSAGES = HELP_MESSAGES.search;

	let { data }: PageProps = $props();
</script>

<HelpPage title={MESSAGES.documentTitle(data.query)} indexable={false}>
	<div class="search-page">
		<h1>{MESSAGES.label}</h1>
		<SearchForm
			variant="prominent"
			action="/help/search"
			label={MESSAGES.label}
			value={data.query}
		/>
		{#if data.results.length > 0}
			<h2>{MESSAGES.resultCount(data.results.length, data.query)}</h2>
			<HelpEntryList entries={data.results} showCategory />
		{:else}
			{#if data.query}
				<h2>{MESSAGES.noResults(data.query)}</h2>
			{/if}
			<p>{data.query ? MESSAGES.noResultsHint : MESSAGES.emptyQuery}</p>
			<p><a href={resolve('/help')}>{MESSAGES.browseTopics}</a></p>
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
