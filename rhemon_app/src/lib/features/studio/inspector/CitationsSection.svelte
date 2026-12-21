<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { DocumentNode } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import PanelSection from '../ui/PanelSection.svelte';
	import { listNodeCitations } from './citations.ts';

	interface Props {
		node: DocumentNode;
		hideWhenEmpty?: boolean;
	}

	let { node, hideWhenEmpty = false }: Props = $props();

	const session = getStudioSession();
	const { editor } = session;

	const citations = $derived(listNodeCitations(editor.document, editor.tree, node));
</script>

{#if citations.length > 0 || !hideWhenEmpty}
	<PanelSection
		title={m.studio_citations_title()}
		badge={citations.length > 0 ? citations.length : undefined}
	>
		{#if citations.length === 0}
			<p class="empty">{m.studio_citations_empty()}</p>
		{:else}
			<ol class="citations">
				{#each citations as citation (citation.sourceId)}
					<li class={['citation', { missing: citation.number === undefined }]}>
						<span class="number">{citation.number ?? '–'}</span>
						<span class="source">
							<span class="title">{citation.title}</span>
							{#if citation.byline}
								<span class="byline">{citation.byline}</span>
							{/if}
						</span>
						{#if citation.occurrences > 1}
							<span class="count">
								<span class="count-value" aria-hidden="true">×{citation.occurrences}</span>
								<span class="visually-hidden">
									{m.studio_citations_cited_times({ count: citation.occurrences })}
								</span>
							</span>
						{/if}
					</li>
				{/each}
			</ol>
			<p class="note">{m.studio_citations_note()}</p>
		{/if}
	</PanelSection>
{/if}

<style>
	.citations {
		display: grid;
		gap: var(--studio-gap-4);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.citation {
		display: grid;
		grid-template-columns: var(--studio-field-height) minmax(0, 1fr) auto;
		align-items: baseline;
		gap: var(--studio-gap-3);
	}

	.number {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		font-variant-numeric: tabular-nums;
		text-align: end;
	}

	.number::before {
		content: '[';
	}

	.number::after {
		content: ']';
	}

	.source {
		display: grid;
		gap: var(--studio-gap-1);
		min-inline-size: 0;
	}

	.title {
		display: -webkit-box;
		overflow: hidden;
		color: var(--studio-text);
		line-height: var(--line-height-snug);
		-webkit-box-orient: vertical;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		overflow-wrap: anywhere;
	}

	.byline,
	.count,
	.note,
	.empty {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
	}

	.count-value {
		font-variant-numeric: tabular-nums;
	}

	.missing .title {
		color: var(--studio-warning);
	}
</style>
