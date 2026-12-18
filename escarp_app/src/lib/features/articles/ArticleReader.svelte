<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { hasFreeLayout } from '#lib/features/documents/layout.ts';
	import {
		createMediaProblemResolver,
		createMediaResolver,
		type DocumentMedia
	} from '#lib/features/media/document-media.ts';
	import ArticleDocument from '#lib/features/reader/ArticleDocument.svelte';
	import ReaderViewToggle from '#lib/features/reader/ReaderViewToggle.svelte';
	import type { PublishedArticle } from './api.ts';
	import ArticleTabs from './ArticleTabs.svelte';

	interface Props {
		article: PublishedArticle;
		media: DocumentMedia;
		active: 'article' | null;
		notice?: Snippet;
		footer?: Snippet;
	}

	let { article, media, active, notice, footer }: Props = $props();

	let readerView = $state(false);

	const hasDesignedLayout = $derived(hasFreeLayout(article.document.nodes[article.document.root]));
	const resolveMedia = $derived(createMediaResolver(media));
	const describeMediaProblem = $derived(createMediaProblemResolver(media));
</script>

{#snippet readerTools()}
	<ReaderViewToggle bind:pressed={readerView} />
{/snippet}

<div class="article-reader">
	<ArticleTabs slug={article.slug} {active} tools={hasDesignedLayout ? readerTools : undefined} />
	{@render notice?.()}
	<ArticleDocument document={article.document} {resolveMedia} {describeMediaProblem} {readerView} />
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
