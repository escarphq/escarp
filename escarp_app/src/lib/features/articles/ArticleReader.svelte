<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { hasDesignedLayout } from '#lib/features/documents/layout.ts';
	import { buildDocumentTree } from '#lib/features/documents/tree.ts';
	import ArticleDocument from '#lib/features/reader/ArticleDocument.svelte';
	import ReaderViewToggle from '#lib/features/reader/ReaderViewToggle.svelte';
	import type { PublishedArticle } from './api.ts';
	import ArticleTabs from './ArticleTabs.svelte';

	interface Props {
		article: PublishedArticle;
		active: 'article' | null;
		notice?: Snippet;
		footer?: Snippet;
	}

	let { article, active, notice, footer }: Props = $props();

	let readerView = $state(false);

	const designed = $derived(
		hasDesignedLayout(article.document, buildDocumentTree(article.document))
	);

	function resolveMedia() {
		return undefined;
	}
</script>

{#snippet readerTools()}
	<ReaderViewToggle bind:pressed={readerView} />
{/snippet}

<div class="article-reader">
	<ArticleTabs slug={article.slug} {active} tools={designed ? readerTools : undefined} />
	{@render notice?.()}
	<ArticleDocument document={article.document} {resolveMedia} {readerView} />
	{#if footer}
		<footer class="article-footer">{@render footer()}</footer>
	{/if}
</div>

<style>
	.article-reader {
		display: grid;
		gap: var(--space-5);
	}

	.article-footer {
		padding-block-start: var(--space-4);
		border-block-start: var(--border-width-thin) solid var(--color-border);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
