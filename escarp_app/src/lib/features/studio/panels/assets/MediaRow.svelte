<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ImageIcon from '@lucide/svelte/icons/image';
	import type { FigureAsset } from './assets.ts';

	interface Props {
		figure: FigureAsset;
		selected: boolean;
		selectable: boolean;
		onselect: () => void;
		onhover: (hovered: boolean) => void;
	}

	let { figure, selected, selectable, onselect, onhover }: Props = $props();
</script>

<li>
	<button
		type="button"
		class={['media-row', { selected }]}
		aria-pressed={selected}
		aria-disabled={selectable ? undefined : true}
		onclick={() => {
			if (selectable) onselect();
		}}
		onpointerenter={() => onhover(selectable)}
		onpointerleave={() => onhover(false)}
	>
		<span class="thumbnail" aria-hidden="true">
			<ImageIcon class="studio-icon" />
		</span>
		<span class="text">
			<span class="label">{figure.label}</span>
			{#if figure.caption !== ''}
				<span class="caption">{figure.caption}</span>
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

	.selected,
	.selected:hover:not([aria-disabled]) {
		background-color: var(--studio-selection-row);
	}

	.thumbnail {
		display: grid;
		flex: none;
		place-items: center;
		inline-size: var(--studio-control-height);
		block-size: var(--studio-control-height);
		border: 1px solid var(--studio-border);
		border-radius: var(--studio-radius);
		background-color: var(--studio-raised);
		color: var(--studio-text-subtle);
	}

	.thumbnail :global(.studio-icon) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
	}

	.selected .thumbnail {
		color: var(--studio-accent-text);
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
		font-size: var(--studio-font-size-sm);
	}

	.caption {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-xs);
	}
</style>
