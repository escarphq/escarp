<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import { onMount } from 'svelte';
	import type { AssetId } from '#lib/features/documents/types.ts';
	import { replaceFigureMedia } from '../../../inspector/inspector-actions.ts';
	import {
		describeCondition,
		describeMedia,
		isEditable,
		listMediaFacts,
		readMedia
	} from '../../../media/media-state.ts';
	import { describeMediaFailure } from '../../../media/messages.ts';
	import { getStudioSession } from '../../../session/studio-session.svelte.ts';
	import ActionButton from '../../../ui/ActionButton.svelte';
	import IconButton from '../../../ui/IconButton.svelte';
	import PanelSection from '../../../ui/PanelSection.svelte';
	import PropertyList from '../../../ui/PropertyList.svelte';
	import AttributionFields from './AttributionFields.svelte';
	import AttributionSummary from '../../../media/view/AttributionSummary.svelte';
	import MediaStatus from '../../../media/view/MediaStatus.svelte';
	import MediaThumbnail from '../../../media/view/MediaThumbnail.svelte';

	interface Props {
		id: AssetId;
		onback: () => void;
	}

	const MISSING_TEXTS = {
		loading: m.studio_figure_loading(),
		unavailable: m.studio_figure_load_failed(),
		missing: m.studio_figure_missing(),
		removed: m.studio_figure_removed()
	} as const;

	let { id, onback }: Props = $props();

	const session = getStudioSession();
	const { editor } = session;
	const { store } = session.media;

	let header: HTMLElement | undefined = $state();
	let busy = $state(false);
	let problem = $state<string | undefined>();

	const entry = $derived(store.find(id));
	const media = $derived(readMedia(entry));
	const condition = $derived(media && describeCondition(media));
	const unpublished = $derived(media?.visibility === 'unpublished');
	const released = $derived(unpublished && media?.releasedAt !== null);
	const deletable = $derived(
		unpublished && (media?.status === 'ready' || media?.status === 'failed')
	);
	const replaceable = $derived.by(() => {
		const [selected, ...others] = editor.selectedIds;
		if (selected === undefined || others.length > 0 || editor.readerPreview) return undefined;
		const node = editor.document.nodes[selected];
		return node.type === 'figure' && node.media !== id ? selected : undefined;
	});
	const missingText = $derived(
		entry === undefined || entry.kind === 'available'
			? MISSING_TEXTS.loading
			: MISSING_TEXTS[entry.kind]
	);

	onMount(() => {
		void store.ensure([id]);
		header?.querySelector('button')?.focus();
	});

	async function withdrawRelease() {
		busy = true;
		problem = undefined;
		const outcome = await store.withdrawRelease(id);
		busy = false;
		if (!outcome.ok) problem = describeMediaFailure(outcome.failure);
	}
</script>

<section class="details" aria-label={m.studio_media_details_label()}>
	<header class="header" bind:this={header}>
		<IconButton icon={ArrowLeft} label={m.studio_action_back()} size="sm" onclick={onback} />
		<h3 class="title">{media ? describeMedia(media) : m.studio_inspector_image()}</h3>
	</header>
	<div class="scroller">
		{#if media && condition}
			<div class="overview">
				<div class="preview">
					<MediaThumbnail
						src={media.status === 'ready' ? media.variants.at(-1)?.url : undefined}
						broken={media.status === 'failed' || media.status === 'removed'}
						fit="contain"
					/>
				</div>
				<MediaStatus {condition} />
				<p class="note">{condition.detail}</p>
				{#if media.status === 'ready'}
					<div class="actions">
						{#if session.mediaChoice}
							<ActionButton primary onclick={() => session.applyMediaChoice(media)}>
								{m.studio_library_use_image()}
							</ActionButton>
						{:else}
							<ActionButton primary onclick={() => session.insertMedia(media)}>
								{m.studio_left_tab_insert()}
							</ActionButton>
							{#if replaceable !== undefined}
								<ActionButton onclick={() => replaceFigureMedia(editor, replaceable, media.id)}>
									{m.studio_media_replace_selected()}
								</ActionButton>
							{/if}
						{/if}
					</div>
				{/if}
			</div>
			<PanelSection title={m.studio_media_origin_license()}>
				{#if isEditable(media) && !released}
					<AttributionFields {media} />
				{:else}
					<AttributionSummary attribution={media.attribution} />
				{/if}
				{#if unpublished && media.status === 'ready'}
					{#if released}
						<p class="note">{m.studio_media_withdraw_note()}</p>
						<ActionButton disabled={busy} onclick={() => void withdrawRelease()}>
							{m.studio_media_withdraw()}
						</ActionButton>
					{:else}
						<ActionButton onclick={() => (session.mediaDialog = { kind: 'release', mediaId: id })}>
							{m.studio_media_release_for_publication()}
						</ActionButton>
					{/if}
				{/if}
				{#if problem}
					<p class="problem" role="alert">{problem}</p>
				{/if}
			</PanelSection>
			<PanelSection title={m.studio_media_file()}>
				<PropertyList properties={listMediaFacts(media)} />
				{#if deletable}
					<ActionButton onclick={() => (session.mediaDialog = { kind: 'delete', mediaId: id })}>
						{m.studio_media_delete_ellipsis()}
					</ActionButton>
				{/if}
			</PanelSection>
		{:else}
			<p class="note missing" role="status">{missingText}</p>
		{/if}
	</div>
</section>

<style>
	.details {
		display: grid;
		grid-template-rows: auto minmax(0, 1fr);
		block-size: 100%;
		min-block-size: 0;
	}

	.header {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-3);
		min-inline-size: 0;
		block-size: var(--studio-panel-header-height);
		padding-inline: var(--studio-gap-3) var(--studio-gap-5);
		border-block-end: 1px solid var(--studio-border);
	}

	.title {
		overflow: hidden;
		font-size: var(--studio-font-size);
		font-weight: var(--font-weight-semibold);
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.scroller {
		overflow-y: auto;
		scrollbar-width: thin;
	}

	.overview {
		display: grid;
		gap: var(--studio-gap-3);
		padding: var(--studio-section-padding);
		border-block-end: 1px solid var(--studio-border);
	}

	.preview {
		overflow: hidden;
		aspect-ratio: 4 / 3;
		border: 1px solid var(--studio-border);
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--studio-gap-3);
		margin-block-start: var(--studio-gap-2);
	}

	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}

	.missing {
		padding: var(--studio-section-padding);
	}

	.problem {
		color: var(--studio-danger);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>
