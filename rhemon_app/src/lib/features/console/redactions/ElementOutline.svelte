<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import type { MediaResolver } from '#lib/features/reader/media.ts';
	import { m } from '#lib/paraglide/messages.js';
	import ChoiceOption from './ChoiceOption.svelte';
	import ElementOutline from './ElementOutline.svelte';
	import { shortenText } from './format.ts';
	import { describeElementKind, describeOutlineItem, type OutlineItem } from './outline.ts';
	import type { SelectedElement } from './selection.svelte.ts';

	interface Props {
		items: readonly OutlineItem[];
		elements: ReadonlyMap<string, SelectedElement>;
		language: string;
		resolveMedia: MediaResolver;
		included?: boolean;
		label?: string;
		ontoggle: (item: OutlineItem) => void;
	}

	const NAME_LENGTH = 60;

	let {
		items,
		elements,
		language,
		resolveMedia,
		included = false,
		label,
		ontoggle
	}: Props = $props();
</script>

{#snippet content(item: OutlineItem)}
	{@const media = item.mediaId === undefined ? undefined : resolveMedia(item.mediaId)}
	<span class="kind">{describeElementKind(item.kind)}</span>
	{#if item.text}
		<span class="text" lang={language || undefined} dir={getContentDirection(language)}>
			{item.text}
		</span>
	{:else if item.kind === 'figure'}
		<span class="empty">{m.console_redaction_figure_without_text()}</span>
	{:else if item.items.length > 0}
		<span class="visually-hidden" lang={language || undefined}>
			{shortenText(describeOutlineItem(item), NAME_LENGTH)}
		</span>
	{/if}
	{#if media}
		<img src={media.src} width={media.width} height={media.height} alt="" loading="lazy" />
	{/if}
{/snippet}

<ul aria-label={label}>
	{#each items as item, index (index)}
		{@const selected = elements.has(item.id)}
		<li>
			{#if item.selectable}
				<ChoiceOption
					checked={included || selected}
					disabled={included}
					onchange={() => ontoggle(item)}
				>
					{@render content(item)}
				</ChoiceOption>
			{:else}
				<p class="fixed">{@render content(item)}</p>
			{/if}
			{#if item.items.length > 0}
				<ElementOutline
					items={item.items}
					{elements}
					{language}
					{resolveMedia}
					included={included || selected}
					{ontoggle}
				/>
			{/if}
		</li>
	{/each}
</ul>

<style>
	ul {
		display: grid;
		gap: var(--space-1);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		min-inline-size: 0;
	}

	li > :global(ul) {
		margin-block: var(--space-1) var(--space-2);
		margin-inline-start: var(--space-2);
		padding-inline-start: var(--space-3);
		border-inline-start: var(--border-width-thin) solid var(--color-border);
	}

	.kind {
		display: block;
		color: var(--color-text-muted);
		font-size: var(--font-size-xs);
		font-weight: var(--font-weight-medium);
	}

	.text {
		display: block;
		line-height: var(--line-height-normal);
		white-space: pre-line;
		overflow-wrap: anywhere;
	}

	.empty {
		color: var(--color-text-muted);
	}

	.fixed {
		padding-block: var(--space-1);
		color: var(--color-text-muted);
	}

	img {
		inline-size: auto;
		max-inline-size: 100%;
		block-size: var(--size-thumbnail);
		margin-block-start: var(--space-1);
		border-radius: var(--radius-sm);
		object-fit: contain;
		object-position: left;
	}
</style>
