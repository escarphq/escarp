<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { hasInlineContent } from '#lib/features/documents/content.ts';
	import type { DocumentNode } from '#lib/features/documents/types.ts';
	import {
		createMediaProblemResolver,
		createMediaResolver,
		type DocumentMedia
	} from '#lib/features/media/document-media.ts';
	import { createRenderContext } from '#lib/features/reader/context.ts';
	import InlineContent from '#lib/features/reader/InlineContent.svelte';
	import NodeRenderer from '#lib/features/reader/NodeRenderer.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { createFragmentDocument } from './fragments.ts';
	import InterfaceText from './InterfaceText.svelte';

	interface Props {
		node: DocumentNode;
		language: string;
		media: DocumentMedia;
	}

	let { node, language, media }: Props = $props();

	const document = $derived(createFragmentDocument([node]));
	const context = $derived({
		...createRenderContext(document, createMediaResolver(media), createMediaProblemResolver(media)),
		priorityFigureId: undefined
	});
</script>

<div
	class={['preview', { figure: node.type === 'figure' }]}
	lang={language}
	dir={getContentDirection(language)}
>
	{#if node.type !== 'heading'}
		<NodeRenderer id={document.root} {context} />
	{:else if hasInlineContent(node.content)}
		<p class="heading"><InlineContent content={node.content} {context} /></p>
	{:else}
		<p><InterfaceText>{m.comparison_section_untitled()}</InterfaceText></p>
	{/if}
</div>

<style>
	.preview {
		min-inline-size: 0;
		max-inline-size: var(--measure-reading);
		font-size: var(--font-size-reading);
		overflow-wrap: anywhere;
	}

	.preview :global(.facts) {
		padding: 0;
		border: 0;
		background-color: transparent;
	}

	.figure {
		max-inline-size: 24rem;
	}

	.heading {
		font-weight: var(--font-weight-semibold);
		line-height: var(--line-height-snug);
	}
</style>
