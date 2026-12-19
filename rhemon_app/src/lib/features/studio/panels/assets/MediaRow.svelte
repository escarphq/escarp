<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { describeCondition, findThumbnail, type MediaEntry } from '../../media/media-state.ts';
	import MediaStatus from '../../media/view/MediaStatus.svelte';
	import MediaThumbnail from '../../media/view/MediaThumbnail.svelte';
	import { truncationTitle } from '../truncation-title.ts';
	import type { FigureAsset } from './assets.ts';

	interface Props {
		figure: FigureAsset;
		entry: MediaEntry | undefined;
		selected: boolean;
		selectable: boolean;
		onselect: () => void;
		onhover: (hovered: boolean) => void;
	}

	let { figure, entry, selected, selectable, onselect, onhover }: Props = $props();

	const media = $derived(entry?.kind === 'available' ? entry.media : undefined);
	const broken = $derived(
		entry?.kind === 'missing' || entry?.kind === 'removed' || media?.status === 'failed'
	);
	const condition = $derived(
		media && media.visibility === 'unpublished' ? describeCondition(media) : undefined
	);
</script>

<li>
	<button
		type="button"
		class={['media-row', { selected, decorative: figure.decorative }]}
		aria-pressed={selected}
		aria-disabled={selectable ? undefined : true}
		onclick={() => {
			if (selectable) onselect();
		}}
		onpointerenter={() => onhover(selectable)}
		onpointerleave={() => onhover(false)}
	>
		<span class="thumbnail" aria-hidden="true">
			<MediaThumbnail src={media && findThumbnail(media)} {broken} />
		</span>
		<span class="text">
			<span class="label" {@attach truncationTitle(figure.label)}>{figure.label}</span>
			{#if figure.caption !== ''}
				<span class="caption">{figure.caption}</span>
			{/if}
			{#if condition}
				<MediaStatus {condition} />
			{/if}
		</span>
	</button>
</li>

<style>
	.media-row {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-4);
		inline-size: 100%;
		padding: var(--studio-gap-2) var(--studio-gap-3);
		border-radius: var(--studio-radius);
		text-align: start;
	}

	.media-row:hover:not([aria-disabled]) {
		background-color: var(--studio-hover);
	}

	.media-row:focus-visible {
		outline: 1px solid var(--studio-accent);
		outline-offset: -1px;
	}

	.selected,
	.selected:hover:not([aria-disabled]) {
		background-color: var(--studio-selection-row);
	}

	.thumbnail {
		display: grid;
		flex: none;
		overflow: hidden;
		inline-size: var(--studio-control-height);
		block-size: var(--studio-control-height);
		border: 1px solid var(--studio-border);
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		color: var(--studio-text-subtle);
	}

	.thumbnail :global(.studio-icon) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
	}

	.selected .thumbnail {
		color: var(--studio-text);
	}

	.text {
		display: grid;
		min-inline-size: 0;
	}

	.label,
	.caption {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.label {
		color: var(--studio-text);
		font-size: var(--studio-font-size);
	}

	.decorative .label {
		color: var(--studio-text-muted);
	}

	.caption {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
	}
</style>
