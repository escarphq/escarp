<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Pencil from '@lucide/svelte/icons/pencil';
	import Plus from '@lucide/svelte/icons/plus';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import { findCitableSource } from '#lib/features/documents/citations.ts';
	import { listSourceEntries } from '#lib/features/studio/panels/assets/assets.ts';
	import { canAddSource } from '#lib/features/studio/sources/studio-sources.svelte.ts';
	import ActionButton from '#lib/features/studio/ui/ActionButton.svelte';
	import IconButton from '#lib/features/studio/ui/IconButton.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getSimpleEditor } from './simple-editor.svelte.ts';
	import { countCitations } from './sources.ts';

	const simple = getSimpleEditor();
	const { editor } = simple.session;
	const headingId = $props.id();

	const sources = $derived(
		listSourceEntries(editor.document, editor.tree).map((source) => ({
			...source,
			editable: findCitableSource(editor.document, source.id) !== undefined,
			citations: countCitations(editor.document, source.id)
		}))
	);
</script>

<section class="sources" aria-labelledby={headingId}>
	<header>
		<h2 id={headingId}>{m.simple_sources_title()}</h2>
		<ActionButton
			disabled={!canAddSource(editor.document)}
			onclick={() => (simple.dialog = { kind: 'source', sourceId: undefined })}
		>
			<span class="add">
				<Plus class="studio-icon" aria-hidden="true" />{m.simple_sources_add()}
			</span>
		</ActionButton>
	</header>
	{#if sources.length === 0}
		<p class="note">{m.simple_sources_empty()}</p>
	{:else}
		<ul>
			{#each sources as source (source.id)}
				<li data-source={source.id}>
					<span class="number">{source.number === undefined ? '–' : `[${source.number}]`}</span>
					<div class="description">
						<p class="title">{source.title}</p>
						<p class="note">
							{#if source.byline !== ''}{source.byline} ·{/if}
							{source.citations === 0
								? m.studio_assets_not_cited()
								: m.simple_sources_cited({ count: source.citations })}
						</p>
					</div>
					{#if source.editable}
						<div class="source-actions">
							<IconButton
								icon={Pencil}
								label={m.simple_sources_edit({ title: source.title })}
								onclick={() => (simple.dialog = { kind: 'source', sourceId: source.id })}
							/>
							<IconButton
								icon={Trash2}
								label={m.simple_sources_remove({ title: source.title })}
								onclick={() => (simple.dialog = { kind: 'remove-source', sourceId: source.id })}
							/>
						</div>
					{/if}
				</li>
			{/each}
		</ul>
	{/if}
</section>

<style>
	.sources {
		display: grid;
		gap: var(--space-3);
		margin-block-start: var(--space-6);
		padding-block-start: var(--space-5);
		border-block-start: var(--border-width-thin) solid var(--color-border);
		font-family: var(--font-family-sans);
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
	}

	header {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
	}

	h2 {
		font-size: var(--font-size-lg);
	}

	.add {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	ul {
		display: grid;
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: grid;
		grid-template-columns: var(--space-6) minmax(0, 1fr) auto;
		gap: var(--space-2);
		padding-block: var(--space-3);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	.number {
		color: var(--color-text-muted);
		font-variant-numeric: tabular-nums;
	}

	.description {
		overflow-wrap: anywhere;
	}

	.title {
		font-weight: var(--font-weight-medium);
	}

	.note {
		color: var(--color-text-muted);
	}

	.source-actions {
		display: flex;
	}
</style>
