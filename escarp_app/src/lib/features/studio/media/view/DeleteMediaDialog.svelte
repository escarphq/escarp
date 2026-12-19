<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import type { ApiFailure } from '#lib/api/client.ts';
	import type { AssetId } from '#lib/features/documents/types.ts';
	import { listFigureMedia } from '#lib/features/media/document-media.ts';
	import { hasCode } from '../../drafts/failures.ts';
	import { getStudioSession } from '../../session/studio-session.svelte.ts';
	import ActionButton from '../../ui/ActionButton.svelte';
	import Dialog from '../../ui/Dialog.svelte';
	import { describeMedia, readMedia } from '../media-state.ts';
	import { describeMediaFailure } from '../messages.ts';

	interface Props {
		mediaId: AssetId;
	}

	interface DraftLink {
		id: string;
		title: string;
	}

	let { mediaId }: Props = $props();

	const session = getStudioSession();
	const { editor, sync } = session;
	const { store } = session.media;

	let dialog: HTMLDialogElement | undefined = $state();
	let busy = $state(false);
	let problem = $state<string | undefined>();
	let usedBy = $state.raw<readonly DraftLink[]>([]);

	const media = $derived(readMedia(store.find(mediaId)));
	const usedHere = $derived(listFigureMedia(editor.document).includes(mediaId));

	async function deleteMedia() {
		busy = true;
		problem = undefined;
		usedBy = [];
		if (sync.unsaved) await sync.flush();
		const outcome = await store.delete(mediaId);
		if (outcome.ok) {
			busy = false;
			session.openMediaId = undefined;
			dialog?.close();
			return;
		}
		problem = describeMediaFailure(outcome.failure);
		usedBy = await listUsingDrafts(outcome.failure);
		busy = false;
	}

	async function listUsingDrafts(failure: ApiFailure): Promise<DraftLink[]> {
		if (!hasCode(failure, 'media_in_use') || failure.kind !== 'error') return [];
		const ids: unknown = failure.details?.draft_ids;
		if (!Array.isArray(ids)) return [];
		const drafts = await session.listDrafts();
		return ids
			.filter((id) => typeof id === 'string')
			.map((id) => {
				const draft = drafts.ok ? drafts.value.find((other) => other.id === id) : undefined;
				return { id, title: draft?.title.trim() || 'Untitled draft' };
			});
	}
</script>

<Dialog
	bind:element={dialog}
	title="Delete image"
	locked={busy}
	onclose={() => (session.mediaDialog = undefined)}
>
	{#if usedHere}
		<p class="notice" role="status">
			This document uses the image. Remove it from the document before you delete it.
		</p>
	{:else}
		<p>Delete “{media ? describeMedia(media) : 'Image'}” permanently? It cannot be restored.</p>
		<p>
			Undo in Studio does not bring back a deleted image. If you undo a step and the image appears
			in the document again, only an empty placeholder is left. Remove or replace it, because the
			draft cannot be saved until then.
		</p>
	{/if}
	{#if problem}
		<div class="notice" role="alert">
			<p>{problem}</p>
			{#if usedBy.length > 0}
				<ul>
					{#each usedBy as draft (draft.id)}
						<li>
							<a href={resolve('/studio/drafts/[draft]', { draft: draft.id })} target="_blank">
								{draft.title}
							</a>
							{#if draft.id === sync.draft?.id}(this draft){/if}
						</li>
					{/each}
				</ul>
			{/if}
		</div>
	{/if}

	{#snippet actions()}
		<ActionButton disabled={busy} onclick={() => dialog?.close()}>
			{usedHere ? 'Close' : 'Cancel'}
		</ActionButton>
		{#if !usedHere}
			<ActionButton primary disabled={busy} onclick={() => void deleteMedia()}>
				{busy ? 'Deleting…' : 'Delete image'}
			</ActionButton>
		{/if}
	{/snippet}
</Dialog>

<style>
	p {
		overflow-wrap: anywhere;
	}

	.notice {
		display: grid;
		gap: var(--studio-gap-3);
		padding: var(--studio-gap-4) var(--studio-gap-5);
		border-inline-start: var(--studio-indicator-width) solid var(--studio-warning);
		background-color: var(--studio-raised);
	}

	ul {
		display: grid;
		gap: var(--studio-gap-2);
		max-block-size: 10rem;
		margin: 0;
		padding-inline-start: var(--studio-gap-6);
		overflow-y: auto;
	}

	a {
		color: var(--studio-accent-text);
	}
</style>
