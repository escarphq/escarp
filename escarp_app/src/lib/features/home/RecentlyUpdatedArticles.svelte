<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { invalidateAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import RetryButton from '#lib/components/ui/RetryButton.svelte';
	import ArticleList from '#lib/features/articles/ArticleList.svelte';
	import type { ArticleListPage, ArticleLoad } from '#lib/features/articles/api.ts';
	import HomeSection from './HomeSection.svelte';

	interface Props {
		result: ArticleLoad<ArticleListPage>;
	}

	let { result }: Props = $props();

	function reloadArticles() {
		void invalidateAll();
	}
</script>

<HomeSection id="recently-updated" title="Recently updated articles">
	{#if !result.ok}
		<p class="state">
			Recently updated articles could not be loaded right now.
			<RetryButton onretry={reloadArticles} />
		</p>
	{:else if result.value.articles.length === 0}
		<p class="state">No articles have been published yet.</p>
	{:else}
		<ArticleList articles={result.value.articles} />
		{#if result.value.nextCursor !== null}
			<p class="more"><a href={resolve('/articles')}>More recently updated articles</a></p>
		{/if}
	{/if}
</HomeSection>

<style>
	.state {
		max-inline-size: var(--measure-reading);
		color: var(--color-text-muted);
	}

	.more {
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
	}
</style>
