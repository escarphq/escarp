<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import Pencil from '@lucide/svelte/icons/pencil';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import type { NodeId } from '#lib/features/documents/types.ts';
	import type { SourceOverview } from '../../sources/source-usage.ts';
	import IconButton from '../../ui/IconButton.svelte';
	import { truncationTitle } from '../truncation-title.ts';

	interface Props {
		source: SourceOverview;
		onedit: () => void;
		onremove: () => void;
		onshow: (id: NodeId) => void;
	}

	let { source, onedit, onremove, onshow }: Props = $props();
</script>

<li data-source={source.id}>
	<details class={['source', { unused: source.count === 0, redacted: !source.editable }]}>
		<summary class="summary">
			<ChevronRight class="studio-icon chevron" aria-hidden="true" />
			<span class="number">{source.number ?? '–'}</span>
			<span class="text">
				<span class="title" {@attach truncationTitle(source.title)}>{source.title}</span>
				{#if source.byline !== ''}
					<span class="byline">{source.byline}</span>
				{/if}
			</span>
			<span class="usage">
				{#if source.count === 0}
					{m.studio_sources_unused()}
				{:else}
					<span aria-hidden="true">×{source.count}</span>
					<span class="visually-hidden">
						{m.studio_citations_cited_times({ count: source.count })}
					</span>
				{/if}
			</span>
		</summary>
		<div class="details">
			{#if source.editable}
				<p class="citation">{source.citation}</p>
			{:else}
				<p class="note">{m.studio_sources_redacted_note()}</p>
			{/if}
			{#if source.count === 0}
				<p class="note">{m.studio_assets_not_cited()}</p>
			{:else}
				<p class="note">{m.studio_sources_cited_in({ count: source.count })}</p>
				<ul class="elements">
					{#each source.elements as element (element.id)}
						<li>
							<button type="button" class="element" onclick={() => onshow(element.id)}>
								{element.label}
							</button>
						</li>
					{/each}
				</ul>
			{/if}
			{#if source.editable}
				<div class="actions">
					<IconButton
						icon={Pencil}
						label={m.simple_sources_edit({ title: source.title })}
						size="sm"
						onclick={onedit}
					/>
					<IconButton
						icon={Trash2}
						label={m.simple_sources_remove({ title: source.title })}
						size="sm"
						onclick={onremove}
					/>
				</div>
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
		flex: none;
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
		flex: 1;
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

	.unused .title,
	.redacted .title {
		color: var(--studio-text-muted);
	}

	.redacted .title {
		font-style: italic;
	}

	.byline,
	.usage {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
	}

	.usage {
		flex: none;
		line-height: calc(var(--studio-font-size) * var(--studio-line-height));
		font-variant-numeric: tabular-nums;
	}

	.unused .usage {
		color: var(--studio-warning);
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

	.elements {
		display: flex;
		flex-wrap: wrap;
		gap: var(--studio-gap-2);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.element {
		max-inline-size: 100%;
		padding: var(--studio-gap-1) var(--studio-gap-3);
		overflow: hidden;
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		color: var(--studio-text);
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.element:hover {
		background-color: var(--studio-hover);
	}

	.element:focus-visible {
		outline: 1px solid var(--studio-accent);
		outline-offset: -1px;
	}

	.actions {
		display: flex;
		gap: var(--studio-gap-1);
		margin-inline-start: calc(var(--studio-gap-2) * -1);
	}
</style>
