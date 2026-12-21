<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { hasDesignedLayout } from '#lib/features/documents/layout.ts';
	import { buildDocumentTree } from '#lib/features/documents/tree.ts';
	import {
		createFormulaResolver,
		type DocumentFormulas
	} from '#lib/features/formulas/document-formulas.ts';
	import {
		createMediaProblemResolver,
		createMediaResolver,
		type DocumentMedia
	} from '#lib/features/media/document-media.ts';
	import ArticleDocument from '#lib/features/reader/ArticleDocument.svelte';
	import ReaderViewToggle from '#lib/features/reader/ReaderViewToggle.svelte';
	import type { PublishedArticle } from './api.ts';
	import ArticleTabs from './ArticleTabs.svelte';
	import TextKindLabel from './TextKindLabel.svelte';

	interface Props {
		article: PublishedArticle;
		media: DocumentMedia;
		formulas?: DocumentFormulas;
		active: 'article' | null;
		languages?: Snippet;
		notice?: Snippet;
		footer?: Snippet;
	}

	let { article, media, formulas, active, languages, notice, footer }: Props = $props();

	let readerView = $state(false);

	const designed = $derived(
		hasDesignedLayout(article.document, buildDocumentTree(article.document))
	);
	const resolveMedia = $derived(createMediaResolver(media));
	const describeMediaProblem = $derived(createMediaProblemResolver(media));
	const resolveFormula = $derived(formulas && createFormulaResolver(formulas));
</script>

{#snippet readerTools()}
	{#if designed}
		<ReaderViewToggle bind:pressed={readerView} />
	{/if}
	{@render languages?.()}
{/snippet}

<div class="article-reader">
	<ArticleTabs address={article} {active} tools={designed || languages ? readerTools : undefined} />
	{@render notice?.()}
	<TextKindLabel kind={article.textKind} />
	<ArticleDocument
		document={article.document}
		language={article.language}
		{resolveMedia}
		{describeMediaProblem}
		{resolveFormula}
		{readerView}
	/>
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
