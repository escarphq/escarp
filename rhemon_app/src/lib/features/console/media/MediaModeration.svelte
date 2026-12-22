<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, tick, untrack } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import SelectField from '#lib/components/ui/SelectField.svelte';
	import StatusMessage from '#lib/features/account-settings/StatusMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import ConsolePanel from '../ConsolePanel.svelte';
	import CursorListView from '../CursorListView.svelte';
	import { FilteredList } from '../filtered-list.svelte.ts';
	import {
		loadModeratedMedia,
		MEDIA_STATUSES,
		MEDIA_VISIBILITIES,
		type MediaFilter,
		type MediaStatus,
		type MediaVisibility,
		type ModeratedMedia
	} from './api.ts';
	import { describeMediaStatus, describeMediaVisibility } from './labels.ts';
	import MediaEntry from './MediaEntry.svelte';
	import { PublicMediaPreviews } from './previews.svelte.ts';
	import RemoveMediaDialog from './RemoveMediaDialog.svelte';

	const ANY = '';

	const media = new FilteredList<ModeratedMedia, MediaFilter>(
		{ owner: null, status: null, visibility: null },
		loadModeratedMedia
	);
	const previews = new PublicMediaPreviews();

	let status = $state<MediaStatus | typeof ANY>(ANY);
	let visibility = $state<MediaVisibility | typeof ANY>(ANY);
	let removing = $state.raw<ModeratedMedia | null>(null);
	let announcement = $state<string | null>(null);
	let heading = $state<HTMLHeadingElement>();

	onMount(() => void media.list.reload());

	$effect(() => {
		const items = media.list.items;
		if (items) untrack(() => void previews.resolve(items));
	});

	async function finishRemoving(removed: ModeratedMedia) {
		removing = null;
		previews.forget(removed.id);
		announcement = m.console_media_removed_message();
		await tick();
		heading?.focus();
		await media.list.reload();
	}
</script>

<ConsolePanel
	title={m.console_media_title()}
	description={m.console_media_description()}
	bind:heading
>
	<p class="note">{m.console_media_preview_note()}</p>
	<StatusMessage message={announcement} />
	<div class="filters">
		<SelectField
			label={m.console_media_filter_status()}
			options={[
				{ value: ANY, label: m.console_filter_any() },
				...MEDIA_STATUSES.map((value) => ({ value, label: describeMediaStatus(value) }))
			]}
			bind:value={status}
			onchange={() => media.apply({ status: status || null })}
		/>
		<SelectField
			label={m.console_media_filter_visibility()}
			options={[
				{ value: ANY, label: m.console_filter_any() },
				...MEDIA_VISIBILITIES.map((value) => ({ value, label: describeMediaVisibility(value) }))
			]}
			bind:value={visibility}
			onchange={() => media.apply({ visibility: visibility || null })}
		/>
	</div>
	{#if media.filter.owner}
		<p class="owner">
			<span>{m.console_media_filter_owner({ username: media.filter.owner.username })}</span>
			<Button variant="quiet" onclick={() => media.apply({ owner: null })}>
				{m.console_media_filter_owner_clear()}
			</Button>
		</p>
	{/if}
	<CursorListView
		list={media.list}
		label={m.console_media_list()}
		failureTitle={m.console_media_load_failed()}
		empty={media.filtered ? m.console_media_none_filtered() : m.console_media_none()}
	>
		{#snippet entry(item: ModeratedMedia)}
			<MediaEntry
				media={item}
				preview={previews.find(item)}
				onowner={() => media.apply({ owner: item.owner })}
				onremove={() => {
					announcement = null;
					removing = item;
				}}
			/>
		{/snippet}
	</CursorListView>
</ConsolePanel>

{#if removing}
	{@const target = removing}
	<RemoveMediaDialog
		media={target}
		ondone={() => void finishRemoving(target)}
		onstale={() => void media.list.reload()}
		onclose={() => (removing = null)}
	/>
{/if}

<style>
	.note {
		max-inline-size: var(--measure-reading);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.filters {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-start;
		gap: var(--space-3) var(--space-4);
	}

	.filters > :global(*) {
		flex: 0 1 var(--size-drawer);
		min-inline-size: 0;
	}

	.owner {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
		overflow-wrap: anywhere;
	}
</style>
