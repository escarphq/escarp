<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { hasInlineContent, listKnownBlocks } from '#lib/features/documents/content.ts';
	import type { TextNode } from '#lib/features/documents/types.ts';
	import type { NodeProps } from '../context.ts';
	import Frame from '../Frame.svelte';
	import InlineContent from '../InlineContent.svelte';

	let { id, node, context }: NodeProps<TextNode> = $props();

	const blocks = $derived(listKnownBlocks(node.blocks));
</script>

<Frame {id} {node} {context} kind="text">
	<div class="text">
		{#each blocks as block, index (index)}
			{#if block.type === 'paragraph'}
				<p><InlineContent content={block.content} {context} /></p>
			{:else if block.type === 'quote'}
				<figure class="quote">
					<blockquote><InlineContent content={block.content} {context} /></blockquote>
					{#if hasInlineContent(block.attribution)}
						<figcaption><InlineContent content={block.attribution} {context} /></figcaption>
					{/if}
				</figure>
			{:else}
				<svelte:element this={block.ordered ? 'ol' : 'ul'} class="list">
					{#each block.items as item, itemIndex (itemIndex)}
						<li><InlineContent content={item} {context} /></li>
					{/each}
				</svelte:element>
			{/if}
		{/each}
	</div>
</Frame>

<style>
	.text {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--type-paragraph-gap, var(--space-4));
		color: var(--type-color, inherit);
		font-family: var(--type-font, var(--font-family-reading));
		font-size: var(
			--type-size,
			max(var(--font-size-sm), calc(var(--font-size-reading) * var(--canvas-scale, 1)))
		);
		font-weight: var(--type-weight, inherit);
		line-height: var(--type-line-height, var(--line-height-reading));
		letter-spacing: var(--type-letter-spacing, normal);
		text-align: var(--type-align, start);
		overflow-wrap: break-word;
	}

	.quote {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-2);
		margin: 0;
		padding-inline-start: var(--space-4);
		border-inline-start: 3px solid var(--color-border);
	}

	.quote > blockquote {
		margin: 0;
	}

	.quote > figcaption {
		color: var(--color-text-muted);
		font-size: 0.875em;
	}

	.list {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-1);
		padding-inline-start: var(--space-5);
	}
</style>
