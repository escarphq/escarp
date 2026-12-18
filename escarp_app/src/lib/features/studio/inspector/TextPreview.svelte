<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { listKnownBlocks, toPlainText } from '#lib/features/documents/content.ts';
	import type { DocumentNode } from '#lib/features/documents/types.ts';
	import PanelSection from '../ui/PanelSection.svelte';

	interface Props {
		node: DocumentNode;
		level: number | undefined;
	}

	let { node, level }: Props = $props();

	const blocks = $derived(node.type === 'text' ? listKnownBlocks(node.blocks) : []);
	const heading = $derived(node.type === 'heading' ? toPlainText(node.content) : '');
</script>

<PanelSection
	title={node.type === 'heading' ? 'Heading' : 'Text'}
	note="Text editing arrives with the text editor. This is a plain-text preview."
>
	{#if node.type === 'heading'}
		{#if level !== undefined}
			<p class="meta">Level {level}, derived from the section depth</p>
		{/if}
		<p class="preview heading">{heading || 'Empty heading'}</p>
	{:else}
		<div class="preview">
			{#each blocks as block, index (index)}
				{#if block.type === 'paragraph'}
					<p>{toPlainText(block.content)}</p>
				{:else}
					<svelte:element this={block.ordered ? 'ol' : 'ul'} class="list">
						{#each block.items as item, itemIndex (itemIndex)}
							<li>{toPlainText(item)}</li>
						{/each}
					</svelte:element>
				{/if}
			{:else}
				<p class="empty">No text</p>
			{/each}
		</div>
	{/if}
</PanelSection>

<style>
	.meta {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
	}

	.preview {
		display: grid;
		gap: var(--studio-gap-4);
		max-block-size: 18rem;
		overflow-y: auto;
		padding: var(--studio-gap-4);
		border-radius: var(--studio-radius);
		background-color: var(--studio-raised);
		color: var(--studio-text-muted);
		line-height: var(--line-height-snug);
		scrollbar-width: thin;
		overflow-wrap: anywhere;
	}

	.heading {
		color: var(--studio-text);
		font-weight: var(--font-weight-semibold);
	}

	.list {
		display: grid;
		gap: var(--studio-gap-2);
		margin: 0;
		padding-inline-start: var(--studio-gap-6);
	}

	.empty {
		color: var(--studio-text-subtle);
	}
</style>
