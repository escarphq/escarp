<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { X } from '@lucide/svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { focusElement } from '#lib/features/auth/focus.ts';
	import type { AssetId } from '#lib/features/documents/types.ts';
	import {
		mediaApi,
		MAX_SEARCH_LENGTH,
		type LibraryMedia
	} from '#lib/features/media/library-api.ts';
	import { describeLicense } from '#lib/features/media/licenses.ts';
	import { localizedDateTimeFormat } from '#lib/i18n/formatting.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { describeSettingsFailure } from './failures.ts';
	import type { DraftAvatar } from './profile-draft.ts';

	interface Props {
		selectedId: AssetId | null;
		onselect: (avatar: DraftAvatar) => void;
		onclose: () => void;
	}

	let { selectedId, onselect, onclose }: Props = $props();

	const uploadFormat = localizedDateTimeFormat({ dateStyle: 'medium' });
	const titleId = $props.id();
	const descriptionId = `${titleId}-description`;

	let dialog = $state<HTMLDialogElement>();
	let grid = $state<HTMLDivElement>();
	let images = $state.raw<readonly LibraryMedia[]>([]);
	let nextCursor = $state<string | null>(null);
	let search = $state('');
	let appliedSearch = $state('');
	let loading = $state(true);
	let failure = $state<string | null>(null);
	let choice = $state<AssetId | null>(null);
	let request: AbortController | undefined;

	const chosen = $derived(images.find((image) => image.id === choice && canBeAvatar(image)));
	const chosenLicense = $derived(describeLicense(chosen?.attribution.license ?? ''));

	onMount(() => {
		choice = selectedId;
		dialog?.showModal();
		void loadImages(null);
		return () => request?.abort();
	});

	function canBeAvatar(image: LibraryMedia): boolean {
		return image.visibility === 'public' || image.releasedAt !== null;
	}

	function describeImage(image: LibraryMedia): string {
		const [description] = image.attribution.description.trim().split('\n', 1);
		return (
			description ||
			m.profile_picker_image_from({ date: uploadFormat().format(new Date(image.createdAt)) })
		);
	}

	async function loadImages(cursor: string | null) {
		request?.abort();
		const current = new AbortController();
		request = current;
		loading = true;
		failure = null;
		const outcome = await mediaApi.listOwn(
			{ status: 'ready', search: appliedSearch, cursor },
			current.signal
		);
		if (current.signal.aborted) return;
		loading = false;
		if (!outcome.ok) {
			failure = describeSettingsFailure(outcome.failure);
			return;
		}
		const known = cursor === null ? [] : images;
		const knownIds = new Set(known.map(({ id }) => id));
		const added = outcome.value.media.filter(({ id }) => !knownIds.has(id));
		images = [...known, ...added];
		nextCursor = outcome.value.nextCursor;
		if (cursor !== null) await focusFirstAdded(added);
	}

	async function focusFirstAdded(added: readonly LibraryMedia[]) {
		const target = added.find(canBeAvatar);
		if (!target) return;
		await focusElement(
			() => grid?.querySelector<HTMLInputElement>(`input[value="${target.id}"]`) ?? undefined
		);
	}

	function searchImages(event: SubmitEvent) {
		event.preventDefault();
		appliedSearch = search;
		images = [];
		nextCursor = null;
		void loadImages(null);
	}

	function confirm() {
		if (!chosen) return;
		onselect({
			mediaId: chosen.id,
			variants: chosen.variants,
			publishedUnder: chosen.visibility === 'public' ? null : chosenLicense
		});
		dialog?.close();
	}
</script>

<dialog
	bind:this={dialog}
	aria-labelledby={titleId}
	aria-describedby={descriptionId}
	{onclose}
	onclick={(event) => {
		if (event.target === dialog) dialog?.close();
	}}
>
	<div class="layout">
		<header>
			<div>
				<h2 id={titleId}>{m.profile_picker_title()}</h2>
				<p id={descriptionId}>{m.profile_picker_description()}</p>
			</div>
			<Button
				variant="quiet"
				aria-label={m.profile_picker_cancel()}
				onclick={() => dialog?.close()}
			>
				<X class="close-icon" aria-hidden="true" />
			</Button>
		</header>

		<div class="content">
			<form class="search" role="search" onsubmit={searchImages}>
				<TextField
					label={m.profile_picker_search()}
					type="search"
					bind:value={search}
					maxlength={MAX_SEARCH_LENGTH}
				/>
				<Button type="submit">{m.profile_picker_search_submit()}</Button>
			</form>

			<p class="status" role="status">
				{#if loading}
					{m.profile_picker_loading()}
				{:else if !failure && images.length === 0}
					{appliedSearch.trim() ? m.profile_picker_no_matches() : m.profile_picker_empty()}
				{/if}
			</p>

			{#if images.length > 0}
				<div class="grid" role="radiogroup" aria-label={m.profile_picker_images()} bind:this={grid}>
					{#each images as image (image.id)}
						{@const usable = canBeAvatar(image)}
						<label class={['choice', { usable }]}>
							<input
								type="radio"
								name="avatar"
								value={image.id}
								bind:group={choice}
								disabled={!usable}
							/>
							<img src={image.variants.at(0)?.url} alt="" loading="lazy" decoding="async" />
							<span class="name">{describeImage(image)}</span>
							{#if !usable}
								<span class="reason">{m.profile_picker_not_released()}</span>
							{/if}
						</label>
					{/each}
				</div>
			{/if}

			{#if failure}
				<FormAlert title={m.profile_picker_failed()} message={failure} />
				<div>
					<Button onclick={() => loadImages(images.length > 0 ? nextCursor : null)}>
						{m.profile_retry()}
					</Button>
				</div>
			{:else if nextCursor !== null}
				<div>
					<Button pending={loading} onclick={() => !loading && loadImages(nextCursor)}>
						{m.profile_picker_more()}
					</Button>
				</div>
			{/if}
		</div>

		<footer>
			<p class="consequence" aria-live="polite">
				{#if chosen?.visibility === 'public'}
					{m.profile_picker_public({ license: chosenLicense })}
				{:else if chosen}
					{m.profile_avatar_publication({ license: chosenLicense })}
				{/if}
			</p>
			<div class="actions">
				<Button onclick={() => dialog?.close()}>{m.profile_picker_cancel()}</Button>
				<Button variant="primary" disabled={!chosen} onclick={confirm}>
					{m.profile_picker_confirm()}
				</Button>
			</div>
		</footer>
	</div>
</dialog>

<style>
	dialog {
		inline-size: min(var(--size-dialog), 100vw - var(--space-6));
		max-inline-size: none;
		max-block-size: calc(100dvh - var(--space-6));
		margin: auto;
		padding: 0;
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-lg);
		background-color: var(--color-surface);
		color: var(--color-text);
		box-shadow: var(--shadow-md);
		overflow: hidden;
	}

	dialog::backdrop {
		background-color: var(--color-backdrop);
	}

	.layout {
		display: flex;
		flex-direction: column;
		max-block-size: calc(100dvh - var(--space-6));
	}

	header,
	footer {
		flex: none;
		padding: var(--space-4) var(--space-5);
	}

	header {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: var(--space-4);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	h2 {
		font-size: var(--font-size-xl);
	}

	header p,
	.status {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	header :global(.close-icon) {
		flex: none;
		inline-size: var(--size-icon-lg);
		block-size: var(--size-icon-lg);
	}

	.content {
		display: grid;
		align-content: start;
		gap: var(--space-4);
		padding: var(--space-5);
		overflow-y: auto;
	}

	.search {
		display: grid;
		grid-template-columns: minmax(0, 1fr) auto;
		align-items: end;
		gap: var(--space-2);
	}

	.status:empty {
		display: none;
	}

	.grid {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(min(var(--size-media-choice), 100%), 1fr));
		gap: var(--space-3);
	}

	.choice {
		position: relative;
		display: grid;
		align-content: start;
		gap: var(--space-1);
		padding: var(--space-2);
		border: var(--border-width-thick) solid transparent;
		border-radius: var(--radius-md);
		font-size: var(--font-size-sm);
		cursor: not-allowed;
	}

	.usable {
		cursor: pointer;
	}

	.usable:hover {
		background-color: var(--color-surface-muted);
	}

	.choice:has(input:checked) {
		border-color: var(--color-accent);
	}

	.choice:has(input:focus-visible) {
		outline: var(--border-width-thick) solid var(--color-focus-ring);
		outline-offset: var(--border-width-thick);
	}

	.choice input {
		position: absolute;
		inset-block-start: var(--space-3);
		inset-inline-start: var(--space-3);
		accent-color: var(--color-accent);
	}

	.choice img {
		inline-size: 100%;
		aspect-ratio: 1;
		border-radius: var(--radius-sm);
		background-color: var(--color-surface-muted);
		object-fit: cover;
	}

	.choice:not(.usable) img {
		opacity: 0.5;
	}

	.name {
		display: -webkit-box;
		overflow: hidden;
		overflow-wrap: anywhere;
		-webkit-box-orient: vertical;
		-webkit-line-clamp: 2;
		line-clamp: 2;
	}

	.reason {
		color: var(--color-text-muted);
	}

	footer {
		display: grid;
		gap: var(--space-3);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.consequence {
		font-size: var(--font-size-sm);
	}

	.consequence:empty {
		display: none;
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--space-2);
	}
</style>
