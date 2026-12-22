<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import '#lib/features/reader/classic-edition.css';
	import { hasDesignedLayout } from '#lib/features/documents/layout.ts';
	import { buildDocumentTree } from '#lib/features/documents/tree.ts';
	import ArticleDocument from '#lib/features/reader/ArticleDocument.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getSimpleEditor } from './simple-editor.svelte.ts';

	interface Props {
		readerView: boolean;
	}

	let { readerView }: Props = $props();

	const { session } = getSimpleEditor();
	const { store } = session.media;

	const showsDesign = $derived(
		!readerView && hasDesignedLayout(session.document, buildDocumentTree(session.document))
	);
</script>

<section class="preview" aria-label={m.simple_preview_label()}>
	<ArticleDocument
		document={session.document}
		language={session.language}
		resolveMedia={store.resolve}
		describeMediaProblem={store.describeProblem}
		resolveFormula={session.formulas.resolve}
		{readerView}
		edition={showsDesign ? undefined : 'classic'}
	/>
</section>

<style>
	.preview {
		font-size: var(--font-size-md);
		line-height: var(--line-height-normal);
	}
</style>
