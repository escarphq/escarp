<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import '#lib/features/reader/classic-edition.css';
	import type { Snippet } from 'svelte';
	import { hasDesignedLayout, resolveLayout } from '#lib/features/documents/layout.ts';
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
	import { listContentsLinks } from '#lib/features/reader/contents-links.ts';
	import ContentsDisclosure from '#lib/features/reader/ContentsDisclosure.svelte';
	import DesignedEdition from '#lib/features/reader/DesignedEdition.svelte';
	import ReaderViewToggle from '#lib/features/reader/ReaderViewToggle.svelte';
	import { m } from '#lib/paraglide/messages.js';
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
		about?: Snippet;
		footer?: Snippet;
	}

	let { article, media, formulas, active, languages, notice, about, footer }: Props = $props();

	let readerView = $state(false);

	const tree = $derived(buildDocumentTree(article.document));
	const designed = $derived(hasDesignedLayout(article.document, tree));
	const showsDesign = $derived(designed && !readerView);
	const fillsFrame = $derived(
		showsDesign &&
			resolveLayout(article.document.nodes[article.document.root], 'wide') !== undefined
	);
	const contents = $derived(
		designed ? listContentsLinks(article.document, tree, article.language) : []
	);
	const edition = $derived(showsDesign ? undefined : 'classic');
	const resolveMedia = $derived(createMediaResolver(media));
	const describeMediaProblem = $derived(createMediaProblemResolver(media));
	const resolveFormula = $derived(formulas && createFormulaResolver(formulas));
</script>

{#snippet readerTools()}
	{#if showsDesign && contents.length > 0}
		<div class={['contents-tool', { 'narrow-only': !fillsFrame }]}>
			<ContentsDisclosure entries={contents} />
		</div>
	{/if}
	{#if designed}
		<ReaderViewToggle bind:pressed={readerView} />
	{/if}
	{@render languages?.()}
{/snippet}

<div class={['article-reader', { 'shows-design': showsDesign }]} data-edition={edition}>
	<ArticleTabs address={article} {active} tools={designed || languages ? readerTools : undefined} />
	{@render notice?.()}
	<TextKindLabel kind={article.textKind} />
	{#if showsDesign}
		<DesignedEdition
			document={article.document}
			language={article.language}
			{resolveMedia}
			{describeMediaProblem}
			{resolveFormula}
		/>
	{:else}
		<ArticleDocument
			document={article.document}
			language={article.language}
			{resolveMedia}
			{describeMediaProblem}
			{resolveFormula}
			{readerView}
			{edition}
			margin={about}
		/>
	{/if}
	{#if footer}
		<footer class="article-footer">
			{#if showsDesign}<h2>{m.article_details_title()}</h2>{/if}
			<div class="facts">{@render footer()}</div>
		</footer>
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

	[data-edition='classic'] > .article-footer {
		margin-block-start: var(--space-3);
		padding-block-start: var(--space-3);
		font-size: var(--font-size-meta);
	}

	[data-edition='classic'] > :global(.text-kind-label) {
		margin-block-end: calc(-1 * var(--space-4));
	}

	.shows-design > :global(.tab-bar + .designed-edition) {
		margin-block-start: calc(var(--space-4) - var(--space-5));
	}

	.shows-design > .article-footer {
		display: grid;
		gap: var(--space-2) var(--gap-margin-column);
		padding-block-start: var(--space-3);
	}

	h2 {
		color: var(--color-text);
		font-size: var(--font-size-section);
	}

	.facts {
		display: grid;
		gap: var(--space-1);
	}

	.shows-design .facts {
		max-inline-size: var(--measure-reading);
	}

	@media (width >= 67rem) {
		[data-edition='classic']
			> :global(
				:is(
					.article-footer,
					.missing-language,
					.notice,
					.protection,
					.revision-notice,
					.text-kind-label
				)
			) {
			margin-inline-start: calc(var(--size-margin-column) + var(--gap-margin-column));
		}

		.narrow-only {
			display: none;
		}

		.shows-design > .article-footer {
			grid-template-columns: var(--size-margin-column) minmax(0, 1fr);
		}
	}
</style>
