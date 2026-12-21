<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import { truncationTitle } from '../truncation-title.ts';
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
				<span class="title" {@attach truncationTitle(source.title)}>{source.title}</span>
				{#if source.byline !== ''}
					<span class="byline">{source.byline}</span>
				{/if}
			</span>
		</summary>
		<div class="details">
			<p class="citation">{source.citation}</p>
			{#if source.number === undefined}
				<p class="note">{m.studio_assets_not_cited()}</p>
			{/if}
		</div>
	</details>
</li>

<style>
	.source {
		--source-number-width: 1.25rem;
		--source-inset: var(--studio-gap-3);
	}

	.summary {
		display: flex;
		align-items: flex-start;
		gap: var(--studio-gap-3);
		padding: var(--studio-gap-2) var(--source-inset);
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

	.summary:focus-visible {
		outline: 1px solid var(--studio-accent);
		outline-offset: -1px;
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
		inline-size: var(--source-number-width);
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		font-variant-numeric: tabular-nums;
		line-height: calc(var(--studio-font-size) * var(--studio-line-height));
		text-align: end;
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
		color: var(--studio-text);
		font-size: var(--studio-font-size);
	}

	.byline {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
	}

	.details {
		display: grid;
		gap: var(--studio-gap-2);
		padding: var(--studio-gap-1) var(--source-inset) var(--studio-gap-4)
			calc(
				var(--source-inset) + var(--studio-icon-size-sm) + var(--source-number-width) +
					var(--studio-gap-3) * 2
			);
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
		overflow-wrap: anywhere;
	}

	.note {
		color: var(--studio-text-subtle);
	}
</style>
