<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Plus from '@lucide/svelte/icons/plus';
	import { getStudioSession } from '../../session/studio-session.svelte.ts';
	import IconButton from '../../ui/IconButton.svelte';
	import PanelSection from '../../ui/PanelSection.svelte';
	import { listFigureAssets, listSourceEntries } from './assets.ts';
	import MediaRow from './MediaRow.svelte';
	import SourceRow from './SourceRow.svelte';

	const SOURCE_EDITING_REASON = 'Editing sources arrives with the source editor.';

	const session = getStudioSession();
	const { editor } = session;

	const figures = $derived(listFigureAssets(editor.document, editor.tree));
	const sources = $derived(listSourceEntries(editor.document, editor.tree));
</script>

<div class="document-assets">
	<PanelSection title="Media">
		{#snippet actions()}
			<span class="count">{figures.length}</span>
			<IconButton
				icon={Plus}
				label="Add image"
				size="sm"
				onclick={() => session.openMediaLibrary()}
			/>
		{/snippet}
		{#if figures.length === 0}
			<p class="empty">No media in this document.</p>
		{:else}
			<ul class="list">
				{#each figures as figure (figure.id)}
					<MediaRow
						{figure}
						entry={figure.media === undefined ? undefined : session.media.store.find(figure.media)}
						selected={editor.selectedIds.includes(figure.id)}
						selectable={editor.can(figure.id, 'select')}
						onselect={() => editor.selection.replace([figure.id])}
						onhover={(hovered) => (editor.hoveredId = hovered ? figure.id : undefined)}
					/>
				{/each}
			</ul>
		{/if}
	</PanelSection>
	<PanelSection title="Sources">
		{#snippet actions()}
			<span class="count">{sources.length}</span>
			<IconButton
				icon={Plus}
				label="Add source"
				size="sm"
				disabled
				reason={SOURCE_EDITING_REASON}
			/>
		{/snippet}
		{#if sources.length === 0}
			<p class="empty">No sources yet.</p>
		{:else}
			<ul class="list">
				{#each sources as source (source.id)}
					<SourceRow {source} />
				{/each}
			</ul>
		{/if}
	</PanelSection>
</div>

<style>
	.document-assets {
		min-block-size: 0;
		overflow-y: auto;
		scrollbar-width: thin;
	}

	.count {
		align-self: center;
		min-inline-size: var(--studio-icon-size-sm);
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		text-align: end;
	}

	.list {
		display: grid;
		margin: 0 calc(var(--studio-gap-2) - var(--studio-gap-5));
		padding: 0;
		list-style: none;
	}

	.empty {
		padding-inline: var(--studio-gap-4);
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
	}
</style>
