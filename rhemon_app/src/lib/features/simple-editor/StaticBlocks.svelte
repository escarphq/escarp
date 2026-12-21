<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { CitationLabeler } from '#lib/features/studio/text/convert.ts';
	import { m } from '#lib/paraglide/messages.js';
	import StaticInlines from './StaticInlines.svelte';

	interface Props {
		blocks: unknown;
		labelCitation: CitationLabeler;
	}

	let { blocks, labelCitation }: Props = $props();

	function listRecords(value: unknown): Record<string, unknown>[] {
		return Array.isArray(value)
			? value.filter(
					(item): item is Record<string, unknown> => typeof item === 'object' && item !== null
				)
			: [];
	}
</script>

{#each listRecords(blocks) as block, index (index)}
	{#if block.type === 'paragraph'}
		<p><StaticInlines content={block.content} {labelCitation} /><br class="line-holder" /></p>
	{:else if block.type === 'list'}
		<svelte:element this={block.ordered === true ? 'ol' : 'ul'} class="studio-list">
			{#each listRecords(block.items) as item, itemIndex (itemIndex)}
				<li><StaticInlines content={item.content} {labelCitation} /></li>
			{/each}
		</svelte:element>
	{:else}
		<div class="studio-opaque-block">{m.studio_text_opaque_label()}</div>
	{/if}
{/each}

<style>
	p:not(:empty) > .line-holder:not(:only-child) {
		display: none;
	}
</style>
