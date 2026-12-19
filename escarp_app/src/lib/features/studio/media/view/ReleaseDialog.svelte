<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { AssetId } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../../session/studio-session.svelte.ts';
	import ActionButton from '../../ui/ActionButton.svelte';
	import Dialog from '../../ui/Dialog.svelte';
	import { describeMedia, findReleaseBlocker, findThumbnail, readMedia } from '../media-state.ts';
	import { describeMediaFailure } from '../messages.ts';
	import AttributionSummary from './AttributionSummary.svelte';
	import MediaThumbnail from './MediaThumbnail.svelte';

	interface Props {
		mediaId: AssetId;
	}

	let { mediaId }: Props = $props();

	const session = getStudioSession();
	const { store } = session.media;

	let dialog: HTMLDialogElement | undefined = $state();
	let busy = $state(false);
	let problem = $state<string | undefined>();

	const media = $derived(readMedia(store.find(mediaId)));
	const blocker = $derived(media && findReleaseBlocker(media.attribution));

	async function release() {
		busy = true;
		problem = undefined;
		const outcome = await store.release(mediaId);
		busy = false;
		if (outcome.ok) dialog?.close();
		else problem = describeMediaFailure(outcome.failure);
	}

	function editDetails() {
		dialog?.close();
		session.publishOpen = false;
		session.openMedia(mediaId);
	}
</script>

<Dialog
	bind:element={dialog}
	title="Release image for publication"
	locked={busy}
	onclose={() => (session.mediaDialog = undefined)}
>
	{#if media}
		<div class="image">
			<span class="preview"><MediaThumbnail src={findThumbnail(media)} /></span>
			<strong>{describeMedia(media)}</strong>
		</div>
		<AttributionSummary attribution={{ ...media.attribution, description: '' }} />
		<p>
			The image becomes public when you publish an article that uses it. From then on everyone can
			see it and reuse it under this license, and neither the license nor the origin can be changed.
		</p>
		<p class="note">Until then only you can see it, and you can withdraw the release.</p>
		{#if blocker}
			<p class="notice" role="status">{blocker.message}</p>
		{/if}
	{:else}
		<p class="notice" role="status">This image is not available any longer.</p>
	{/if}
	{#if problem}
		<p class="notice" role="alert">{problem}</p>
	{/if}

	{#snippet actions()}
		<ActionButton disabled={busy} onclick={() => dialog?.close()}>Cancel</ActionButton>
		{#if media}
			<ActionButton disabled={busy} primary={blocker !== undefined} onclick={editDetails}>
				Edit details
			</ActionButton>
			{#if !blocker}
				<ActionButton primary disabled={busy} onclick={() => void release()}>
					{busy ? 'Releasing…' : 'Release image'}
				</ActionButton>
			{/if}
		{/if}
	{/snippet}
</Dialog>

<style>
	.image {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-5);
		min-inline-size: 0;
		overflow-wrap: anywhere;
	}

	.preview {
		flex: none;
		overflow: hidden;
		inline-size: 4rem;
		block-size: 3rem;
		border: 1px solid var(--studio-border);
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
	}

	.note {
		color: var(--studio-text-muted);
	}

	.notice {
		padding: var(--studio-gap-4) var(--studio-gap-5);
		border-inline-start: var(--studio-indicator-width) solid var(--studio-warning);
		background-color: var(--studio-raised);
	}
</style>
