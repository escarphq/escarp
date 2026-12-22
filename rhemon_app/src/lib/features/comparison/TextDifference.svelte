<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { tick } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { TextSegment } from './api.ts';
	import type { SourceTitles } from './content-details.ts';
	import InterfaceText from './InterfaceText.svelte';
	import SegmentText from './SegmentText.svelte';
	import { buildTextBlocks, type TextParagraph, type TextPart } from './text-blocks.ts';
	import TextRun from './TextRun.svelte';

	const WORD_SPACE = ' ';

	interface Props {
		segments: readonly TextSegment[];
		language: string;
		sourceTitles: SourceTitles;
	}

	let { segments, language, sourceTitles }: Props = $props();

	const blocks = $derived(buildTextBlocks(segments));
	const expanded = new SvelteSet<string>();

	let container = $state<HTMLElement>();

	function isDeletion(part: TextPart | undefined): boolean {
		return part?.kind === 'segment' && part.segment.operation === 'delete';
	}

	async function expand(key: string) {
		expanded.add(key);
		await tick();
		container?.querySelector<HTMLElement>(`[data-expanded="${key}"]`)?.focus();
	}
</script>

{#snippet expandButton(key: string)}
	<button type="button" lang="" onclick={() => expand(key)}>
		<InterfaceText>{m.comparison_show_unchanged()}</InterfaceText>
	</button>
{/snippet}

{#snippet paragraphText(paragraph: TextParagraph, blockKey: string)}
	{#each paragraph.parts as part, index (index)}{@const key = `${blockKey}-${index}`}{#if part.kind === 'segment'}<SegmentText
				segment={part.segment}
				separated={isDeletion(paragraph.parts[index - 1])}
				{sourceTitles}
			/>{:else if expanded.has(key)}<span data-expanded={key} tabindex="-1">
				{part.text}
			</span>{:else}{WORD_SPACE}{@render expandButton(
				key
			)}{/if}{/each}{#if paragraph.breakOperation}<TextRun operation={paragraph.breakOperation}>
			<InterfaceText>
				<span aria-hidden="true">¶</span><span class="visually-hidden">
					{m.comparison_paragraph_break()}
				</span>
			</InterfaceText>
		</TextRun>{/if}
{/snippet}

<div
	bind:this={container}
	class="text-difference"
	lang={language}
	dir={getContentDirection(language)}
>
	{#each blocks as block, index (index)}
		{@const key = String(index)}
		{#if block.kind === 'paragraph'}
			<p>{@render paragraphText(block.paragraph, key)}</p>
		{:else if expanded.has(key)}
			<div class="paragraphs" data-expanded={key} tabindex="-1">
				{#each block.paragraphs as paragraph, position (position)}
					<p>{@render paragraphText(paragraph, `${key}-${position}`)}</p>
				{/each}
			</div>
		{:else}
			<div>{@render expandButton(key)}</div>
		{/if}
	{/each}
</div>

<style>
	.text-difference,
	.paragraphs {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-3);
	}

	p {
		max-inline-size: var(--measure-reading);
		font-size: var(--font-size-reading);
		font-family: var(--font-family-reading);
		line-height: var(--line-height-reading);
		overflow-wrap: anywhere;
		text-wrap: wrap;
	}

	button {
		min-block-size: var(--space-5);
		padding: 0;
		border: 0;
		background-color: transparent;
		color: var(--color-accent);
		font-family: var(--font-family-sans);
		font-size: var(--font-size-meta);
		text-decoration: underline;
		text-underline-offset: 0.2em;
		cursor: pointer;
	}

	button:hover {
		color: var(--color-accent-hover);
	}
</style>
