<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { tooltip } from '../../ui/tooltip.ts';
	import BlockPreview from './BlockPreview.svelte';
	import type { LibraryDisplay, LibraryItem } from './library.ts';
	import { findBlockPreview } from './previews.ts';

	interface Props {
		item: LibraryItem;
		display: LibraryDisplay;
		reason: string | undefined;
		focusable: boolean;
		onclick: () => void;
		onkeydown: (event: KeyboardEvent) => void;
		onfocus: () => void;
	}

	let { item, display, reason, focusable, onclick, onkeydown, onfocus }: Props = $props();

	const preview = $derived(display === 'preview' ? findBlockPreview(item.id) : undefined);
</script>

<button
	type="button"
	class={['library-item', preview ? 'tile' : 'compact']}
	aria-disabled={reason ? true : undefined}
	tabindex={focusable ? 0 : -1}
	data-library-item
	{@attach tooltip({ label: item.label, detail: reason ?? item.description }, 'right')}
	{onclick}
	{onkeydown}
	{onfocus}
>
	{#if preview}
		<span class="preview">
			<BlockPreview marks={preview} />
		</span>
	{:else}
		<item.icon class="studio-icon" aria-hidden="true" />
	{/if}
	<span class="label">{item.label}</span>
	{#if reason}
		<span class="visually-hidden">. {reason}</span>
	{/if}
</button>

<style>
	.library-item {
		inline-size: 100%;
		border-radius: var(--studio-radius);
		color: var(--studio-text);
		text-align: start;
		transition:
			background-color var(--studio-duration) linear,
			color var(--studio-duration) linear;
	}

	.library-item:focus-visible {
		outline: 1px solid var(--studio-accent);
		outline-offset: -1px;
	}

	.compact {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-4);
		block-size: var(--studio-tree-row-height);
		padding-inline: var(--studio-gap-3);
	}

	.compact :global(.studio-icon) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
		color: var(--studio-text-subtle);
	}

	.compact:hover:not([aria-disabled]) {
		background-color: var(--studio-hover);
	}

	.compact:hover:not([aria-disabled]) :global(.studio-icon) {
		color: var(--studio-text);
	}

	.compact:active:not([aria-disabled]) {
		background-color: var(--studio-pressed);
	}

	.compact[aria-disabled],
	.compact[aria-disabled] :global(.studio-icon) {
		color: var(--studio-text-disabled);
	}

	.tile {
		--tile-preview-ratio: 19 / 12;
		--tile-disabled-opacity: 0.7;

		display: grid;
		gap: var(--studio-gap-2);
		padding: var(--studio-gap-2);
	}

	.preview {
		display: block;
		aspect-ratio: var(--tile-preview-ratio);
		padding: var(--studio-gap-2);
		border: 1px solid var(--studio-border);
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		color: var(--studio-text-muted);
		transition:
			border-color var(--studio-duration) linear,
			color var(--studio-duration) linear;
	}

	.tile .label {
		padding-inline: var(--studio-gap-1);
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
	}

	.tile:hover:not([aria-disabled]) .preview {
		border-color: var(--studio-border-strong);
		background-color: var(--studio-field-hover);
		color: var(--studio-text);
	}

	.tile:hover:not([aria-disabled]) .label {
		color: var(--studio-text);
	}

	.tile[aria-disabled] .preview {
		color: var(--studio-text-muted);
	}

	.tile[aria-disabled] .preview :global(.block-preview) {
		opacity: var(--tile-disabled-opacity);
	}

	.tile[aria-disabled] .label {
		color: var(--studio-text-subtle);
	}

	.tile[aria-disabled]:hover .preview {
		border-color: var(--studio-border-strong);
	}

	.label {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
</style>
