<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import Plus from '@lucide/svelte/icons/plus';
	import type { LibraryMedia } from '#lib/features/media/library-api.ts';
	import { describeCondition, describeMedia, findThumbnail } from '../../../media/media-state.ts';
	import { writeMediaTransfer } from '../../../media/media-transfer.ts';
	import IconButton from '../../../ui/IconButton.svelte';
	import { truncationTitle } from '../../truncation-title.ts';
	import MediaStatus from '../../../media/view/MediaStatus.svelte';
	import MediaThumbnail from '../../../media/view/MediaThumbnail.svelte';

	interface Props {
		media: LibraryMedia;
		focusable: boolean;
		showStatus: boolean;
		onopen: () => void;
		oninsert: () => void;
		onkeydown: (event: KeyboardEvent) => void;
		onfocus: () => void;
	}

	let { media, focusable, showStatus, onopen, oninsert, onkeydown, onfocus }: Props = $props();

	const label = $derived(describeMedia(media));
	const insertable = $derived(media.status === 'ready');

	function startDrag(event: DragEvent) {
		if (event.dataTransfer) writeMediaTransfer(event.dataTransfer, media.id);
	}
</script>

<li class="tile">
	<button
		type="button"
		class="open"
		data-media-tile={media.id}
		tabindex={focusable ? 0 : -1}
		draggable={insertable}
		ondragstart={startDrag}
		onclick={onopen}
		{onkeydown}
		{onfocus}
	>
		<span class="preview">
			<MediaThumbnail
				src={findThumbnail(media)}
				broken={media.status === 'failed' || media.status === 'removed'}
			/>
		</span>
		<span class="label" {@attach truncationTitle(label)}>{label}</span>
		{#if showStatus}
			<MediaStatus condition={describeCondition(media)} />
		{/if}
	</button>
	{#if insertable}
		<IconButton
			class="quick-insert"
			icon={Plus}
			label={m.studio_command_insert_image()}
			size="sm"
			tabindex={-1}
			onclick={oninsert}
		/>
	{/if}
</li>

<style>
	.tile {
		position: relative;
		min-inline-size: 0;
	}

	.open {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--studio-gap-1);
		inline-size: 100%;
		padding: var(--studio-gap-2);
		border-radius: var(--studio-radius);
		text-align: start;
	}

	.open:hover {
		background-color: var(--studio-hover);
	}

	.open:focus-visible {
		outline: 1px solid var(--studio-accent);
		outline-offset: -1px;
	}

	.preview {
		display: block;
		overflow: hidden;
		aspect-ratio: 4 / 3;
		margin-block-end: var(--studio-gap-1);
		border: 1px solid var(--studio-border);
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
	}

	.open:hover .preview {
		border-color: var(--studio-border-strong);
	}

	.label {
		overflow: hidden;
		color: var(--studio-text);
		font-size: var(--studio-font-size-sm);
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.tile :global(.quick-insert) {
		position: absolute;
		inset-block-start: var(--studio-gap-4);
		inset-inline-end: var(--studio-gap-4);
		background-color: var(--studio-panel);
		color: var(--studio-text);
		box-shadow: 0 0 0 1px var(--studio-border-strong);
		opacity: 0;
	}

	.tile:hover :global(.quick-insert),
	.tile:focus-within :global(.quick-insert) {
		opacity: 1;
	}

	@media (hover: none) {
		.tile :global(.quick-insert) {
			opacity: 1;
		}
	}
</style>
