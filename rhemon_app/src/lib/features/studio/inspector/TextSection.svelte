<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { listKnownBlocks, toPlainText } from '#lib/features/documents/content.ts';
	import type { DocumentNode } from '#lib/features/documents/types.ts';
	import PanelSection from '../ui/PanelSection.svelte';
	import PropertyList from '../ui/PropertyList.svelte';
	import { formatBlockCount, formatWordCount, summarizeTextBlocks } from './text-summary.ts';

	interface Props {
		node: DocumentNode;
	}

	let { node }: Props = $props();

	const READ_ONLY_NOTE = m.studio_text_read_only_note();

	const blocks = $derived(node.type === 'text' ? listKnownBlocks(node.blocks) : []);
	const heading = $derived(node.type === 'heading' ? toPlainText(node.content) : '');
	const summary = $derived(summarizeTextBlocks(node.type === 'text' ? node.blocks : []));
</script>

<PanelSection title={m.studio_element_text()}>
	{#if node.type === 'heading'}
		<p class={['preview', 'heading', { empty: heading === '' }]}>
			{heading || m.studio_text_empty_heading()}
		</p>
	{:else}
		<div class="preview">
			{#each blocks as block, index (index)}
				{#if block.type === 'paragraph'}
					<p>{toPlainText(block.content)}</p>
				{:else if block.type === 'quote'}
					<blockquote>{toPlainText(block.content)}</blockquote>
				{:else}
					<svelte:element this={block.ordered ? 'ol' : 'ul'} class="list">
						{#each block.items as item, itemIndex (itemIndex)}
							<li>{toPlainText(item)}</li>
						{/each}
					</svelte:element>
				{/if}
			{:else}
				<p class="empty">{m.studio_text_none()}</p>
			{/each}
		</div>
		<PropertyList
			properties={[
				{ label: m.studio_text_blocks(), value: formatBlockCount(summary) },
				{ label: m.studio_text_length(), value: formatWordCount(summary.words) }
			]}
		/>
	{/if}
	<p class="note">{READ_ONLY_NOTE}</p>
</PanelSection>

<style>
	.preview {
		display: grid;
		gap: var(--studio-gap-4);
		max-block-size: 14rem;
		overflow-y: auto;
		padding: var(--studio-gap-3) var(--studio-gap-4);
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		color: var(--studio-text-muted);
		line-height: var(--line-height-snug);
		scrollbar-width: thin;
		overflow-wrap: anywhere;
	}

	.heading {
		color: var(--studio-text);
		font-weight: var(--font-weight-semibold);
	}

	.preview > blockquote {
		margin: 0;
		padding-inline-start: var(--studio-gap-4);
		border-inline-start: 2px solid var(--studio-border-strong);
	}

	.list {
		display: grid;
		gap: var(--studio-gap-2);
		margin: 0;
		padding-inline-start: var(--studio-gap-6);
	}

	.empty,
	.heading.empty {
		color: var(--studio-text-subtle);
		font-weight: inherit;
	}

	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>
