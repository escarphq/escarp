<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveLayout } from '#lib/features/documents/layout.ts';
	import type { ArticleDocument as DocumentModel } from '#lib/features/documents/types.ts';
	import type { FormulaResolver } from '#lib/features/formulas/math-tree.ts';
	import ArticleDocument from './ArticleDocument.svelte';
	import type { MediaProblemResolver, MediaResolver } from './media.ts';

	interface Props {
		document: DocumentModel;
		language?: string;
		resolveMedia: MediaResolver;
		describeMediaProblem?: MediaProblemResolver;
		resolveFormula?: FormulaResolver;
	}

	let { document, language, resolveMedia, describeMediaProblem, resolveFormula }: Props = $props();

	const designWidth = $derived(resolveLayout(document.nodes[document.root], 'wide')?.width);
</script>

<div
	class="designed-edition"
	data-edition="designed"
	style:--design-width={designWidth === undefined ? undefined : `${designWidth}px`}
>
	<ArticleDocument {document} {language} {resolveMedia} {describeMediaProblem} {resolveFormula} />
</div>

<style>
	.designed-edition {
		--radius-sm: 0.25rem;
		--radius-md: 0.5rem;
		--radius-lg: 1rem;
		--frame-width: calc(var(--width-content) - 2 * var(--space-5));
		--grown-width: max(100%, min(var(--design-width, 0px), 100vw - 2 * var(--space-5)));

		min-inline-size: 0;
	}

	.designed-edition :global(.source-list) {
		gap: var(--space-3) var(--gap-margin-column);
		margin-block-start: var(--space-5);
		padding-block-start: var(--space-3);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.designed-edition :global(.canvas + .source-list) {
		margin-block-start: var(--space-7);
		border-block-start-color: var(--color-rule);
	}

	.designed-edition :global(.source-list > h2) {
		padding-block-end: 0;
		border-block-end: 0;
		font-size: var(--font-size-section);
	}

	.designed-edition :global(.source-list :is(ol, ul)) {
		font-size: var(--font-size-meta);
		line-height: var(--line-height-normal);
	}

	.designed-edition :global(.source-list li::marker) {
		font-variant-numeric: normal;
	}

	.designed-edition :global(.source-list li:target) {
		border-radius: var(--radius-sm);
		box-shadow: 0 0 0 var(--space-1) var(--color-surface-muted);
	}

	@media (width >= 67rem) {
		.designed-edition :global(.source-list) {
			grid-template-columns: var(--size-margin-column) minmax(0, var(--measure-reading));
		}
	}

	@media (width >= 96rem) {
		.designed-edition {
			inline-size: var(--grown-width);
			margin-inline: calc((100% - var(--grown-width)) / 2);
		}

		.designed-edition :global(.source-list) {
			max-inline-size: var(--frame-width);
			margin-inline: auto;
		}
	}
</style>
