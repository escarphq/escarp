<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Plus from '@lucide/svelte/icons/plus';
	import { findCitableSource } from '#lib/features/documents/citations.ts';
	import { listSourceEntries } from '#lib/features/studio/panels/assets/assets.ts';
	import { canAddSource } from '#lib/features/studio/sources/studio-sources.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { getSimpleEditor } from './simple-editor.svelte.ts';
	import { countSourceCitations } from '#lib/features/studio/sources/source-removal.ts';

	const simple = getSimpleEditor();
	const { editor } = simple.session;
	const headingId = $props.id();

	const citable = $derived(simple.textEditor !== undefined);

	const sources = $derived(
		listSourceEntries(editor.document, editor.tree).map((source) => ({
			...source,
			editable: findCitableSource(editor.document, source.id) !== undefined,
			citations: countSourceCitations(editor.document, source.id)
		}))
	);
</script>

<section class="sources" aria-labelledby={headingId}>
	<header>
		<h2 id={headingId}>{m.simple_sources_title()}</h2>
		<button
			type="button"
			class="simple-action"
			disabled={!canAddSource(editor.document)}
			onclick={() => (simple.dialog = { kind: 'source', sourceId: undefined })}
		>
			<Plus class="studio-icon" aria-hidden="true" />{m.simple_sources_add()}
		</button>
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
							{#if source.byline !== ''}<span>{source.byline}</span>{/if}
							<span>
								{source.citations === 0
									? m.studio_assets_not_cited()
									: m.simple_sources_cited({ count: source.citations })}
							</span>
						</p>
					</div>
					{#if source.editable}
						<div class="source-actions">
							<button
								type="button"
								class="simple-action"
								aria-label={m.simple_sources_cite({ title: source.title })}
								aria-disabled={!citable || undefined}
								title={citable ? undefined : m.simple_toolbar_no_text()}
								onmousedown={(event) => event.preventDefault()}
								onclick={() => {
									if (citable) simple.dialog = { kind: 'citation', sourceId: source.id };
								}}
							>
								{m.simple_sources_action_cite()}
							</button>
							<button
								type="button"
								class="simple-action"
								aria-label={m.simple_sources_edit({ title: source.title })}
								onclick={() => (simple.dialog = { kind: 'source', sourceId: source.id })}
							>
								{m.simple_sources_action_edit()}
							</button>
							<button
								type="button"
								class="simple-action"
								aria-label={m.simple_sources_remove({ title: source.title })}
								onclick={() => (simple.dialog = { kind: 'remove-source', sourceId: source.id })}
							>
								{m.simple_sources_action_remove()}
							</button>
						</div>
					{/if}
				</li>
			{/each}
		</ul>
	{/if}
</section>

<style>
	.sources {
		inline-size: 100%;
		max-inline-size: var(--row-content-width, 100%);
		margin-block-start: var(--space-4);
		border-block-start: var(--border-width-thin) solid var(--color-rule);
	}

	.sources > * {
		font-family: var(--font-family-sans);
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
	}

	header {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		justify-content: space-between;
		gap: 0 var(--space-4);
		padding-block: var(--space-3);
	}

	h2 {
		font-size: var(--font-size-section);
		line-height: var(--line-height-snug);
	}

	ul {
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: grid;
		grid-template-columns: var(--space-6) minmax(0, 1fr) auto;
		gap: 0 var(--space-2);
		padding-block: var(--space-2);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.number {
		color: var(--color-text-muted);
	}

	.description {
		overflow-wrap: anywhere;
	}

	.title {
		font-weight: var(--font-weight-medium);
	}

	.note {
		display: flex;
		flex-wrap: wrap;
		gap: 0 var(--space-3);
		color: var(--color-text-muted);
	}

	li .note {
		font-size: var(--font-size-meta);
	}

	.source-actions {
		display: flex;
		flex-wrap: wrap;
		align-items: start;
		gap: 0 var(--space-4);
		margin-inline-start: var(--space-3);
	}

	@media (width < 40rem) {
		.source-actions {
			grid-column: 2 / -1;
			margin-inline-start: 0;
		}
	}
</style>
