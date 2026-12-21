<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ArticleDocument from '#lib/features/reader/ArticleDocument.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getSimpleEditor } from './simple-editor.svelte.ts';

	interface Props {
		readerView: boolean;
	}

	let { readerView }: Props = $props();

	const { session } = getSimpleEditor();
	const { store } = session.media;
</script>

<section class="preview" aria-label={m.simple_preview_label()}>
	<ArticleDocument
		document={session.document}
		language={session.language}
		resolveMedia={store.resolve}
		describeMediaProblem={store.describeProblem}
		resolveFormula={session.formulas.resolve}
		{readerView}
	/>
</section>

<style>
	.preview {
		padding-block: var(--space-5) var(--space-7);
		font-size: var(--font-size-md);
		line-height: var(--line-height-normal);
	}
</style>
