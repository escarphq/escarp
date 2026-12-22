<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ImageIcon from '@lucide/svelte/icons/image';
	import Info from '@lucide/svelte/icons/info';
	import { untrack } from 'svelte';
	import TextArea from '#lib/components/ui/TextArea.svelte';
	import { hasInlineContent } from '#lib/features/documents/content.ts';
	import { setFigureDecorative } from '#lib/features/studio/inspector/inspector-actions.ts';
	import { describeCondition, readMedia } from '#lib/features/studio/media/media-state.ts';
	import MediaStatus from '#lib/features/studio/media/view/MediaStatus.svelte';
	import MediaThumbnail from '#lib/features/studio/media/view/MediaThumbnail.svelte';
	import ActionButton from '#lib/features/studio/ui/ActionButton.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { ActionMenuEntry } from './action-menu.ts';
	import { createCitationLabeler } from './citation-marks.ts';
	import EditableField from './EditableField.svelte';
	import EditorRowFrame from './EditorRowFrame.svelte';
	import type { BlockRow } from './outline.ts';
	import { listBlockActions } from './row-actions.ts';
	import { getSimpleEditor } from './simple-editor.svelte.ts';
	import StaticInlines from './StaticInlines.svelte';

	interface Props {
		row: BlockRow;
	}

	const MAX_ALT_LENGTH = 2000;

	let { row }: Props = $props();

	const simple = getSimpleEditor();
	const { session } = simple;

	const node = $derived(session.document.nodes[row.id]);
	const mediaId = $derived(typeof node.media === 'string' ? node.media : undefined);
	const entry = $derived(mediaId === undefined ? undefined : session.media.store.find(mediaId));
	const media = $derived(readMedia(entry));
	const condition = $derived(media && describeCondition(media));
	const releasable = $derived(
		media?.status === 'ready' && media.visibility === 'unpublished' && media.releasedAt === null
	);
	const alt = $derived(typeof node.alt === 'string' ? node.alt : '');
	const decorative = $derived(node.decorative === true);
	const labelCitation = $derived(createCitationLabeler(session.document));
	const missingText = $derived.by(() => {
		if (entry === undefined || entry.kind === 'loading') return m.studio_figure_loading();
		if (entry.kind === 'removed') return m.studio_figure_removed();
		return entry.kind === 'missing' ? m.studio_figure_missing() : m.studio_figure_load_failed();
	});

	function listActions(): ActionMenuEntry[] {
		return [
			{
				id: 'replace',
				label: m.simple_figure_replace(),
				icon: ImageIcon,
				run: () => (simple.dialog = { kind: 'replace-image', nodeId: row.id })
			},
			{
				id: 'details',
				label: m.simple_figure_details(),
				icon: Info,
				disabled: media === undefined,
				run: showDetails
			},
			...listBlockActions(simple, row)
		];
	}

	function showDetails() {
		simple.dialog = { kind: 'replace-image', nodeId: untrack(() => row.id) };
		session.openMediaId = mediaId;
	}
</script>

<EditorRowFrame {row} actionsLabel={m.simple_row_image_actions()} actions={listActions}>
	<div class="simple-element" role="group" aria-label={m.studio_element_figure()}>
		<p class="simple-element-title">{m.studio_element_figure()}</p>
		<div class="figure">
			<div class="preview">
				<MediaThumbnail
					src={media?.status === 'ready' ? media.variants.at(-1)?.url : undefined}
					broken={media === undefined && entry !== undefined && entry.kind !== 'loading'}
					fit="contain"
				/>
			</div>
			<div class="fields">
				{#if condition}
					{#if condition.tone !== 'public'}
						<div class="condition">
							<MediaStatus {condition} />
							<p class="note">{condition.detail}</p>
							{#if releasable && mediaId !== undefined}
								<ActionButton onclick={() => (session.mediaDialog = { kind: 'release', mediaId })}>
									{m.studio_media_release_for_publication()}
								</ActionButton>
							{/if}
						</div>
					{/if}
				{:else}
					<p class="note">{missingText}</p>
				{/if}
				<TextArea
					label={m.studio_inspector_alt_text()}
					rows={2}
					maxlength={MAX_ALT_LENGTH}
					hint={decorative ? undefined : m.simple_figure_alt_hint()}
					disabled={decorative}
					bind:value={() => alt, (value) => simple.setAlt(row.id, value)}
				/>
				<label class="decorative">
					<input
						type="checkbox"
						checked={decorative}
						onchange={(event) => {
							session.finishTextEdit();
							setFigureDecorative(session.editor, row.id, event.currentTarget.checked);
						}}
					/>
					<span>{m.simple_figure_decorative()}</span>
				</label>
				<div class="caption">
					<span class="caption-label" aria-hidden="true">{m.studio_text_target_caption()}</span>
					<EditableField
						target={{ id: row.id }}
						class="caption-text"
						label={m.studio_text_target_caption()}
						placeholder={m.simple_figure_caption_placeholder()}
						empty={!hasInlineContent(node.caption)}
					>
						<StaticInlines content={node.caption} {labelCitation} />
					</EditableField>
				</div>
			</div>
		</div>
	</div>
</EditorRowFrame>

<style>
	.figure {
		display: grid;
		grid-template-columns: 12rem minmax(0, 1fr);
		gap: var(--space-3) var(--space-4);
	}

	.preview {
		overflow: hidden;
		block-size: 9rem;
		background-color: var(--color-surface-muted);
	}

	.fields {
		display: grid;
		align-content: start;
		gap: var(--space-3);
	}

	.fields :global(textarea) {
		min-block-size: var(--space-8);
	}

	.condition {
		display: grid;
		justify-items: start;
		gap: var(--space-2);
	}

	.note {
		color: var(--color-text-muted);
	}

	.decorative {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		min-block-size: 1.5rem;
	}

	.decorative input {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		accent-color: var(--color-accent);
	}

	.caption {
		display: grid;
		gap: var(--space-1);
	}

	.caption-label {
		font-weight: var(--font-weight-medium);
	}

	@media (width < 40rem) {
		.figure {
			grid-template-columns: minmax(0, 1fr);
		}
	}
</style>
