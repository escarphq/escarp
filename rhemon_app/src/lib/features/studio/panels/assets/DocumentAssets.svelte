<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import Plus from '@lucide/svelte/icons/plus';
	import type { NodeId } from '#lib/features/documents/types.ts';
	import { showNode } from '../../shell/show-node.ts';
	import { getStudioSession } from '../../session/studio-session.svelte.ts';
	import { listSourceOverviews } from '../../sources/source-usage.ts';
	import { canAddSource, describeSourceLimit } from '../../sources/studio-sources.svelte.ts';
	import IconButton from '../../ui/IconButton.svelte';
	import PanelSection from '../../ui/PanelSection.svelte';
	import { listBackgroundAssets, listFigureAssets } from './assets.ts';
	import MediaRow from './MediaRow.svelte';
	import SourceRow from './SourceRow.svelte';

	const session = getStudioSession();
	const { editor } = session;

	const figures = $derived(listFigureAssets(editor.document, editor.tree));
	const backgrounds = $derived(listBackgroundAssets(editor.document, editor.tree));
	const sources = $derived(listSourceOverviews(editor.document, editor.tree));
	const addable = $derived(canAddSource(editor.document));
</script>

<div class="document-assets">
	<PanelSection title={m.studio_assets_media()}>
		{#snippet actions()}
			<span class="count">{figures.length + backgrounds.length}</span>
			<IconButton
				icon={Plus}
				label={m.studio_assets_add_image()}
				size="sm"
				onclick={() => session.openMediaLibrary()}
			/>
		{/snippet}
		{#if figures.length + backgrounds.length === 0}
			<p class="empty">{m.studio_assets_no_media()}</p>
		{:else}
			<ul class="list">
				{#each figures as figure (figure.id)}
					<MediaRow
						label={figure.label}
						caption={figure.caption}
						muted={figure.decorative}
						entry={figure.media === undefined ? undefined : session.media.store.find(figure.media)}
						selected={editor.selectedIds.includes(figure.id)}
						selectable={editor.can(figure.id, 'select')}
						onselect={() => editor.selection.replace([figure.id])}
						onhover={(hovered) => (editor.hoveredId = hovered ? figure.id : undefined)}
					/>
				{/each}
				{#each backgrounds as background (background.id)}
					{@const isPage = background.id === editor.tree.root}
					<MediaRow
						label={background.label}
						muted
						entry={session.media.store.find(background.media)}
						selected={isPage
							? editor.selectedIds.length === 0
							: editor.selectedIds.includes(background.id)}
						selectable={isPage || editor.can(background.id, 'select')}
						onselect={() => void showNode(session, background.id)}
						onhover={(hovered) =>
							(editor.hoveredId = hovered && !isPage ? background.id : undefined)}
					/>
				{/each}
			</ul>
		{/if}
	</PanelSection>
	<PanelSection title={m.studio_field_sources()}>
		{#snippet actions()}
			<span class="count">{sources.length}</span>
			<IconButton
				icon={Plus}
				label={m.studio_assets_add_source()}
				size="sm"
				disabled={!addable}
				reason={describeSourceLimit()}
				onclick={() => session.sources.openSource()}
			/>
		{/snippet}
		{#if sources.length === 0}
			<p class="empty">{m.studio_assets_no_sources()}</p>
		{:else}
			<ul class="list">
				{#each sources as source (source.id)}
					<SourceRow
						{source}
						onedit={() => session.sources.openSource(source.id)}
						onremove={() => session.sources.openRemoval(source.id)}
						onshow={(id: NodeId) => void showNode(session, id)}
					/>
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
