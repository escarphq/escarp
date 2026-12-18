<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { page } from '$app/state';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import SearchForm from '#lib/features/search/SearchForm.svelte';

	const query = $derived(page.url.searchParams.get('q')?.trim() ?? '');
	const title = $derived(query ? `${query} – Search` : 'Search');
</script>

<PageLayout width="reading" {title}>
	<h1>Search</h1>
	<div class="form">
		<SearchForm variant="prominent" value={query} />
	</div>
	<Notice title="Search is not available yet">
		Escarp cannot search articles yet, so no results are shown.
		{#if query}
			Results for “{query}” will appear here once search is available.
		{/if}
	</Notice>
</PageLayout>

<style>
	h1 {
		font-size: var(--font-size-2xl);
	}

	.form {
		margin-block: var(--space-4) var(--space-5);
	}
</style>
