<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import PageFrame from '#lib/components/encyclopedia/PageFrame.svelte';
	import PageHeading from '#lib/components/encyclopedia/PageHeading.svelte';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import type { ArticleHeading } from './api.ts';
	import ArticleHead from './ArticleHead.svelte';
	import ArticleTabs from './ArticleTabs.svelte';
	import { displayArticleTitle, isTitleMissing } from './title.ts';

	interface Props {
		article: ArticleHeading;
		pageTitle: string;
		canonicalPath: string;
		heading: string;
		explanation: string;
		active?: 'history' | 'discussion' | null;
		margin?: Snippet;
		children: Snippet;
	}

	let {
		article,
		pageTitle,
		canonicalPath,
		heading: view,
		explanation,
		active = 'history',
		margin,
		children
	}: Props = $props();
</script>

<ArticleHead title={pageTitle} description="" {canonicalPath} indexable={false} />

<PageFrame title={pageTitle} marginLabel={view} margin={notes}>
	{#snippet tabs()}
		<ArticleTabs address={article} {active} />
	{/snippet}
	{#snippet heading()}
		<PageHeading
			title={displayArticleTitle(article.title)}
			lead={view}
			language={isTitleMissing(article.title) ? undefined : article.language}
			direction={isTitleMissing(article.title) ? undefined : getContentDirection(article.language)}
		/>
	{/snippet}
	<div class="article-page">{@render children()}</div>
</PageFrame>

{#snippet notes()}
	<div class="notes">
		<p>{explanation}</p>
		{@render margin?.()}
	</div>
{/snippet}

<style>
	.article-page {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-5);
	}

	.notes {
		display: grid;
		gap: var(--space-4);
		padding-block-start: var(--space-2);
		border-block-start: var(--border-width-thin) solid var(--color-rule);
	}

	@media (width < 67rem) {
		.notes {
			border-block-start-color: var(--color-border);
		}
	}

	.notes :global(a) {
		text-decoration: none;
	}

	.notes :global(a:hover) {
		text-decoration: underline;
	}
</style>
