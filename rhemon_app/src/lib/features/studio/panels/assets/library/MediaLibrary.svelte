<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import Upload from '@lucide/svelte/icons/upload';
	import { onMount, tick, untrack } from 'svelte';
	import { resolve } from '$app/paths';
	import type { AssetId } from '#lib/features/documents/types.ts';
	import {
		MAX_SEARCH_LENGTH,
		UPLOAD_CONTENT_TYPES,
		type LibraryMedia
	} from '#lib/features/media/library-api.ts';
	import { findTransferKind } from '../../../media/media-transfer.ts';
	import { describeAccess, describeMediaFailure } from '../../../media/messages.ts';
	import type { OwnMediaFilter } from '../../../media/studio-media.svelte.ts';
	import { getStudioSession } from '../../../session/studio-session.svelte.ts';
	import ActionButton from '../../../ui/ActionButton.svelte';
	import IconButton from '../../../ui/IconButton.svelte';
	import SelectField from '../../../ui/SelectField.svelte';
	import { findNextItem } from '../../insert/grid-navigation.ts';
	import SearchField from '../../SearchField.svelte';
	import MediaTile from './MediaTile.svelte';
	import UploadList from './UploadList.svelte';

	interface Props {
		owned: boolean;
		returnTo: AssetId | undefined;
	}

	const TILE_SELECTOR = '[data-media-tile]';
	const FILTERS: readonly { value: OwnMediaFilter; label: string }[] = [
		{ value: 'all', label: m.studio_library_filter_all() },
		{ value: 'private', label: m.studio_library_filter_private() },
		{ value: 'published', label: m.studio_status_published_label() },
		{ value: 'failed', label: m.studio_media_state_failed_label() },
		{ value: 'removed', label: m.studio_media_state_removed_label() }
	];

	let { owned, returnTo }: Props = $props();

	const session = getStudioSession();
	const { access, own, shared, uploads } = session.media;

	let grid: HTMLUListElement | undefined = $state();
	let fileInput: HTMLInputElement | undefined = $state();
	let activeId = $state<AssetId | undefined>(untrack(() => returnTo));
	let announcement = $state('');
	let receiving = $state(false);

	const listing = $derived(owned ? own : shared);
	const closed = $derived(owned && access.state !== 'open' ? access.state : undefined);
	const uploading = $derived(
		new Set<AssetId | undefined>(owned ? uploads.all.map(({ mediaId }) => mediaId) : [])
	);
	const items = $derived(closed ? [] : listing.media.filter(({ id }) => !uploading.has(id)));
	const focusId = $derived(items.some(({ id }) => id === activeId) ? activeId : items[0]?.id);
	const searchLabel = $derived(
		owned ? m.studio_library_search_own() : m.studio_library_search_public()
	);
	const emptyText = $derived.by(() => {
		if (listing.narrowed) return m.studio_library_no_match();
		return owned ? m.studio_library_empty_own() : m.studio_library_empty_public();
	});

	onMount(() => {
		listing.open();
		const index = items.findIndex(({ id }) => id === returnTo);
		if (index !== -1) void tick().then(() => focusTile(index));
	});

	function addFiles(files: Iterable<File>) {
		for (const file of files) uploads.add(file);
	}

	function useMedia(media: LibraryMedia) {
		if (session.mediaChoice) {
			session.applyMediaChoice(media);
			announcement = m.studio_library_applied();
			return;
		}
		session.insertMedia(media);
		announcement = m.studio_library_inserted();
	}

	function listTiles(): HTMLElement[] {
		return [...(grid?.querySelectorAll<HTMLElement>(TILE_SELECTOR) ?? [])];
	}

	function focusTile(index: number) {
		activeId = items[index]?.id;
		listTiles()[index]?.focus();
	}

	function handleTileKeydown(event: KeyboardEvent) {
		const index = items.findIndex(({ id }) => id === focusId);
		const boxes = listTiles().map((tile) => tile.getBoundingClientRect());
		const next = findNextItem(boxes, index, event.key);
		if (next === undefined) return;
		event.preventDefault();
		focusTile(next);
	}

	function handleSearchKeydown(event: KeyboardEvent) {
		if (event.key !== 'ArrowDown' || items.length === 0) return;
		event.preventDefault();
		focusTile(0);
	}

	function acceptsFiles(event: DragEvent): boolean {
		return owned && findTransferKind(event.dataTransfer) === 'files';
	}

	function handleDragOver(event: DragEvent) {
		if (!acceptsFiles(event)) return;
		event.preventDefault();
		receiving = true;
	}

	function handleDragLeave(event: DragEvent & { currentTarget: HTMLElement }) {
		if (!event.currentTarget.contains(event.relatedTarget as Node | null)) receiving = false;
	}

	function handleDrop(event: DragEvent) {
		receiving = false;
		if (!acceptsFiles(event)) return;
		event.preventDefault();
		addFiles(event.dataTransfer?.files ?? []);
	}
</script>

<div
	class={['media-library', { receiving }]}
	role="group"
	aria-label={owned ? m.studio_assets_own() : m.studio_library_public_media()}
	ondragover={handleDragOver}
	ondragleave={handleDragLeave}
	ondrop={handleDrop}
>
	<div class={['toolbar', { owned }]}>
		<SearchField
			label={searchLabel}
			placeholder={searchLabel}
			maxlength={MAX_SEARCH_LENGTH}
			bind:value={listing.search}
			onkeydown={handleSearchKeydown}
		/>
		{#if owned}
			<IconButton
				icon={Upload}
				label={m.studio_library_upload()}
				onclick={() => fileInput?.click()}
			/>
			<input
				bind:this={fileInput}
				type="file"
				multiple
				hidden
				accept={UPLOAD_CONTENT_TYPES.join(',')}
				aria-label={m.studio_library_image_files()}
				onchange={(event) => {
					addFiles(event.currentTarget.files ?? []);
					event.currentTarget.value = '';
				}}
			/>
			<div class="filter">
				<SelectField
					label={m.studio_assets_show()}
					hiddenLabel
					options={FILTERS}
					value={own.filter}
					onchange={(filter: OwnMediaFilter) => (own.filter = filter)}
				/>
			</div>
		{/if}
	</div>
	<div class="scroller" aria-busy={listing.phase === 'loading'}>
		{#if closed}
			<div class="notice" role="status">
				<p>{describeAccess(closed)}</p>
				<a href={resolve('/login')} target="_blank">{m.studio_action_sign_in_new_tab()}</a>
			</div>
		{/if}
		{#if owned && uploads.all.length > 0}
			<UploadList />
		{/if}
		{#if items.length > 0}
			<ul class="grid" bind:this={grid}>
				{#each items as media (media.id)}
					<MediaTile
						{media}
						focusable={media.id === focusId}
						showStatus={owned}
						onopen={() => (session.openMediaId = media.id)}
						insertLabel={session.mediaChoice
							? m.studio_library_use_image()
							: m.studio_command_insert_image()}
						oninsert={() => useMedia(media)}
						onkeydown={handleTileKeydown}
						onfocus={() => (activeId = media.id)}
					/>
				{/each}
			</ul>
		{/if}
		{#if !closed}
			{#if listing.phase === 'failed' && listing.failure}
				<div class="notice" role="alert">
					<p>{describeMediaFailure(listing.failure)}</p>
					<ActionButton onclick={() => void listing.reload()}>
						{m.studio_action_try_again()}
					</ActionButton>
				</div>
			{:else if listing.phase === 'loading' && items.length === 0}
				<p class="empty" role="status">{m.studio_library_loading()}</p>
			{:else if listing.phase === 'ready' && items.length === 0 && uploading.size === 0}
				<p class="empty">{emptyText}</p>
			{/if}
			{#if listing.hasMore && listing.phase !== 'failed'}
				<div class="more">
					<ActionButton
						disabled={listing.phase !== 'ready'}
						onclick={() => void listing.loadMore()}
					>
						{listing.phase === 'loading-more'
							? m.studio_library_loading_more()
							: m.studio_library_load_more()}
					</ActionButton>
				</div>
			{/if}
		{/if}
	</div>
	<p class="visually-hidden" aria-live="polite">{announcement}</p>
</div>

<style>
	.media-library {
		display: grid;
		grid-template-rows: auto minmax(0, 1fr);
		min-block-size: 0;
	}

	.receiving {
		box-shadow: inset 0 0 0 1px var(--studio-accent);
	}

	.toolbar {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--studio-gap-3) var(--studio-gap-2);
		padding: 0 var(--studio-gap-4) var(--studio-gap-4);
		border-block-end: 1px solid var(--studio-border);
	}

	.toolbar.owned {
		grid-template-columns: minmax(0, 1fr) auto;
	}

	.filter {
		display: grid;
		grid-column: 1 / -1;
	}

	.scroller {
		overflow-y: auto;
		scrollbar-width: thin;
		min-block-size: 0;
	}

	.grid {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(6.5rem, 1fr));
		gap: var(--studio-gap-2) var(--studio-gap-1);
		margin: 0;
		padding: var(--studio-gap-3);
		list-style: none;
	}

	.notice {
		display: grid;
		justify-items: start;
		gap: var(--studio-gap-4);
		padding: var(--studio-gap-5);
		color: var(--studio-text-muted);
		line-height: var(--line-height-snug);
	}

	.notice a {
		color: var(--studio-accent-text);
	}

	.empty {
		padding: var(--studio-gap-5);
		color: var(--studio-text-subtle);
		line-height: var(--line-height-snug);
	}

	.more {
		display: grid;
		justify-content: center;
		padding: var(--studio-gap-3) var(--studio-gap-4) var(--studio-gap-5);
	}
</style>
