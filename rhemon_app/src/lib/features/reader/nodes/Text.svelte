<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { listKnownBlocks } from '#lib/features/documents/content.ts';
	import type { TextNode } from '#lib/features/documents/types.ts';
	import { findFrameLayouts, type NodeProps } from '../context.ts';
	import Frame from '../Frame.svelte';
	import InlineContent from '../InlineContent.svelte';

	let { id, node, context }: NodeProps<TextNode> = $props();

	const blocks = $derived(listKnownBlocks(node.blocks));
</script>

<Frame
	{id}
	frames={node.frames}
	layouts={findFrameLayouts(context, id)}
	trims={context.frameTrims.get(id)}
	kind="text"
>
	<div class="text">
		{#each blocks as block, index (index)}
			{#if block.type === 'paragraph'}
				<p><InlineContent content={block.content} {context} /></p>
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
		gap: var(--space-4);
		font-family: var(--font-family-reading);
		font-size: max(var(--font-size-sm), calc(var(--font-size-reading) * var(--canvas-scale, 1)));
		line-height: var(--line-height-reading);
		overflow-wrap: break-word;
	}

	.list {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-1);
		padding-inline-start: var(--space-5);
	}
</style>
