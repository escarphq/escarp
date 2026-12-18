<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import type { SourceEntry } from './assets.ts';

	interface Props {
		source: SourceEntry;
	}

	let { source }: Props = $props();
</script>

<li>
	<details class="source">
		<summary class="summary">
			<ChevronRight class="studio-icon chevron" aria-hidden="true" />
			<span class="number">{source.number ?? '–'}</span>
			<span class="text">
				<span class="title">{source.title}</span>
				{#if source.byline !== ''}
					<span class="byline">{source.byline}</span>
				{/if}
			</span>
		</summary>
		<div class="details">
			<p class="citation">{source.citation}</p>
			{#if source.number === undefined}
				<p class="note">Not cited in the text.</p>
			{/if}
		</div>
	</details>
</li>

<style>
	.summary {
		display: flex;
		align-items: flex-start;
		gap: var(--studio-gap-3);
		padding: var(--studio-gap-2) var(--studio-gap-3);
		border-radius: var(--studio-radius);
		list-style: none;
		cursor: default;
	}

	.summary::-webkit-details-marker {
		display: none;
	}

	.summary:hover {
		background-color: var(--studio-hover);
	}

	.summary :global(.chevron) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
		margin-block-start: var(--studio-gap-1);
		color: var(--studio-text-subtle);
		transition: transform var(--studio-duration) var(--easing-standard);
	}

	.source[open] .summary :global(.chevron) {
		transform: rotate(90deg);
	}

	.number {
		flex: none;
		min-inline-size: var(--studio-icon-size-sm);
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: inherit;
	}

	.text {
		display: grid;
		min-inline-size: 0;
	}

	.title,
	.byline {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.title {
		font-size: var(--studio-font-size-sm);
	}

	.byline {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-xs);
	}

	.details {
		display: grid;
		gap: var(--studio-gap-2);
		padding: var(--studio-gap-1) var(--studio-gap-3) var(--studio-gap-4)
			calc(var(--studio-gap-3) * 3 + var(--studio-icon-size-sm) * 2);
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
		overflow-wrap: anywhere;
	}

	.note {
		color: var(--studio-text-subtle);
	}
</style>
