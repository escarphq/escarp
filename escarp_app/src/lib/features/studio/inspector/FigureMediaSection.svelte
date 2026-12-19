<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { DocumentNode } from '#lib/features/documents/types.ts';
	import { describeCondition, readMedia } from '../media/media-state.ts';
	import AttributionSummary from '../media/view/AttributionSummary.svelte';
	import MediaStatus from '../media/view/MediaStatus.svelte';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import PanelSection from '../ui/PanelSection.svelte';

	interface Props {
		node: DocumentNode;
	}

	let { node }: Props = $props();

	const session = getStudioSession();

	const mediaId = $derived(typeof node.media === 'string' ? node.media : undefined);
	const entry = $derived(mediaId === undefined ? undefined : session.media.store.find(mediaId));
	const media = $derived(readMedia(entry));
	const condition = $derived(media && describeCondition(media));
	const releasable = $derived(
		media?.status === 'ready' && media.visibility === 'unpublished' && media.releasedAt === null
	);
	const missingText = $derived.by(() => {
		if (entry === undefined || entry.kind === 'loading') return 'Loading image…';
		if (entry.kind === 'removed') return 'This image was removed from Escarp.';
		return entry.kind === 'missing'
			? 'This image does not exist or is not available to you.'
			: 'The image could not be loaded.';
	});
</script>

<PanelSection title="Image">
	{#if media && condition && mediaId !== undefined}
		<div class="status">
			<MediaStatus {condition} />
			<p class="note">{condition.detail}</p>
		</div>
		<AttributionSummary attribution={media.attribution} />
		<div class="actions">
			<ActionButton onclick={() => session.openMedia(mediaId)}>Show details</ActionButton>
			{#if releasable}
				<ActionButton onclick={() => (session.mediaDialog = { kind: 'release', mediaId })}>
					Release…
				</ActionButton>
			{/if}
		</div>
	{:else}
		<p class="note">{missingText}</p>
		<div class="actions">
			<ActionButton onclick={() => session.openMediaLibrary()}>Choose another image</ActionButton>
		</div>
	{/if}
</PanelSection>

<style>
	.status {
		display: grid;
		gap: var(--studio-gap-2);
	}

	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--studio-gap-3);
	}
</style>
