<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import './article-layout.css';
	import './box-style.css';
	import type { Snippet } from 'svelte';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { listContents } from '#lib/features/documents/headings.ts';
	import type { ArticleDocument } from '#lib/features/documents/types.ts';
	import type { FormulaResolver } from '#lib/features/formulas/math-tree.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale, getTextDirection } from '#lib/paraglide/runtime.js';
	import BackgroundCredits from './BackgroundCredits.svelte';
	import { describeBox } from './box-style.ts';
	import BoxPaint from './BoxPaint.svelte';
	import { nestContents } from './contents.ts';
	import { createRenderContext, type Edition } from './context.ts';
	import { formatCanvasStyle, listFreeLayoutClasses } from './layout-style.ts';
	import type { MediaProblemResolver, MediaResolver } from './media.ts';
	import NodeRenderer from './NodeRenderer.svelte';
	import References from './References.svelte';
	import TableOfContents from './TableOfContents.svelte';

	interface Props {
		document: ArticleDocument;
		language?: string;
		resolveMedia: MediaResolver;
		describeMediaProblem?: MediaProblemResolver;
		resolveFormula?: FormulaResolver;
		readerView?: boolean;
		edition?: Edition;
		margin?: Snippet;
	}

	const REFERENCES_ID = 'references';
	const FURTHER_READING_ID = 'further-reading';
	const MAIN_HEADING_LEVEL = 2;
	const CLASSIC_CONTENTS_DEPTH = 2;

	let {
		document,
		language,
		resolveMedia,
		describeMediaProblem,
		resolveFormula,
		readerView = false,
		edition,
		margin
	}: Props = $props();

	const context = $derived(
		createRenderContext(document, resolveMedia, describeMediaProblem, resolveFormula, edition)
	);
	const freeLayoutClasses = $derived(
		readerView ? '' : listFreeLayoutClasses(context.layouts).join(' ')
	);
	const canvasStyle = $derived(
		formatCanvasStyle(context.layouts, context.canvasHeights.get(document.root))
	);
	const box = $derived(describeBox(document.nodes[document.root]));
	const contentsDepth = $derived(edition === 'classic' ? CLASSIC_CONTENTS_DEPTH : undefined);
	const contentsEntries = $derived(
		nestContents([
			...listContents(document, context.tree, contentsDepth).map(
				({ headingId, title, removed }) => ({
					id: headingId,
					title: removed ? m.reader_heading_removed() : title,
					language: removed ? getLocale() : language,
					level: context.headingLevels.get(headingId) ?? MAIN_HEADING_LEVEL
				})
			),
			...(context.citationNumbers.size > 0
				? [{ id: REFERENCES_ID, title: m.reader_references(), level: MAIN_HEADING_LEVEL }]
				: [])
		])
	);
	const rootId = $derived(context.tree.root);
	const partIds = $derived(rootId === undefined ? [] : (context.tree.children.get(rootId) ?? []));
	const contentsFollowTitle = $derived(
		edition === 'classic' &&
			contentsEntries.length > 0 &&
			document.nodes[partIds[0]]?.type === 'heading'
	);
</script>

<div class="article-document" data-edition={edition}>
	<div
		class={['document-layout', freeLayoutClasses, { designed: !readerView }]}
		style={canvasStyle || undefined}
	>
		{#if contentsEntries.length > 0 || margin}
			<div class="contents">
				{#if contentsEntries.length > 0}
					<TableOfContents entries={contentsEntries} />
				{/if}
				{@render margin?.()}
			</div>
		{/if}
		<article class="article">
			<div
				class={['canvas', box.classes]}
				data-tone={box.tone}
				style={box.style || undefined}
				lang={language}
				dir={getContentDirection(language)}
			>
				{#if contentsFollowTitle}
					{#each partIds as partId, index (partId)}
						<NodeRenderer id={partId} {context} />
						{#if index === 0}
							<div class="contents-below-title" lang={getLocale()} dir={getTextDirection()}>
								<TableOfContents entries={contentsEntries} collapsible />
							</div>
						{/if}
					{/each}
				{:else if rootId !== undefined}
					<NodeRenderer id={rootId} {context} />
				{/if}
				{#if box.paint}
					<BoxPaint paint={box.paint} {context} />
				{/if}
			</div>
			<References {context} referencesId={REFERENCES_ID} furtherReadingId={FURTHER_READING_ID} />
			<BackgroundCredits {context} />
		</article>
	</div>
</div>
