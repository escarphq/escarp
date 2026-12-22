<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { untrack } from 'svelte';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import Button from '#lib/components/ui/Button.svelte';
	import {
		describeSettingsFailure,
		isFailureCode
	} from '#lib/features/account-settings/failures.ts';
	import { focusElement } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { CursorList } from '#lib/features/console/cursor-list.svelte.ts';
	import CursorListView from '#lib/features/console/CursorListView.svelte';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { loadNotifications, markNotificationsRead, type AccountNotification } from './api.ts';
	import NotificationEntry from './NotificationEntry.svelte';
	import NotificationFilter from './NotificationFilter.svelte';
	import { getUnreadNotifications } from './unread-notifications.svelte.ts';

	const UNREAD_PARAMETER = 'unread';

	const unreadNotifications = getUnreadNotifications();
	const unreadOnly = $derived(page.url.searchParams.get(UNREAD_PARAMETER) === 'true');
	const list = new CursorList<AccountNotification>((cursor) =>
		loadNotifications(unreadOnly, cursor)
	);

	let marking = $state(false);
	let marked = $state(false);
	let failure = $state<string | null>(null);
	let confirmation = $state<HTMLElement>();

	const hasUnread = $derived(list.items?.some(({ read }) => !read) ?? false);

	$effect(() => {
		void unreadOnly;
		untrack(showFiltered);
	});

	function showFiltered() {
		marked = false;
		failure = null;
		list.clear();
		void list.reload();
	}

	function showAsRead(newestReadId: string) {
		const items = list.items ?? [];
		const newestRead = items.findIndex(({ id }) => id === newestReadId);
		if (newestRead < 0) return;
		list.items = items.map((item, index) => (index < newestRead ? item : { ...item, read: true }));
	}

	async function markAllAsRead() {
		const newestSeen = list.items?.at(0);
		if (marking || !newestSeen) return;
		marking = true;
		failure = null;
		const result = await markNotificationsRead(newestSeen.id);
		if (result.ok) {
			void unreadNotifications.refresh();
			if (unreadOnly) await list.reload();
			else showAsRead(newestSeen.id);
			marked = true;
			void focusElement(() => confirmation);
		} else if (isFailureCode(result.failure, 'not_found')) {
			failure = m.notifications_mark_missing();
			await list.reload();
		} else {
			failure = describeSettingsFailure(result.failure);
		}
		marking = false;
	}
</script>

<div class="notifications">
	<NotificationFilter {unreadOnly}>
		{#snippet tools()}
			{#if hasUnread}
				<Button variant="quiet" class="mark-read" pending={marking} onclick={markAllAsRead}>
					{m.notifications_mark_read()}
				</Button>
			{:else if marked}
				<p bind:this={confirmation} class="muted" tabindex="-1">{m.notifications_marked_read()}</p>
			{/if}
		{/snippet}
	</NotificationFilter>
	{#if failure}
		<FormAlert title={m.notifications_mark_failed()} message={failure} />
	{/if}
	<CursorListView
		{list}
		label={m.account_notifications()}
		failureTitle={m.notifications_failed()}
		empty={unreadOnly ? m.notifications_empty_unread() : m.notifications_empty()}
	>
		{#snippet entry(notification: AccountNotification)}
			<NotificationEntry {notification} />
		{/snippet}
	</CursorListView>
	{#if !unreadOnly && list.items?.length === 0 && !list.failure}
		<p class="muted">
			<InlineMessage message={(watchlist: string) => m.notifications_empty_hint({ watchlist })}>
				<a href={resolve('/watchlist')}>{m.account_watchlist()}</a>
			</InlineMessage>
		</p>
	{/if}
</div>

<style>
	.notifications {
		--list-entry-padding: var(--space-2);

		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-1);
		container: notifications / inline-size;
	}

	.notifications :global(.mark-read) {
		min-block-size: var(--size-control-sm);
		padding-inline: 0;
		border-inline-width: 0;
		color: var(--color-accent);
		font-weight: var(--font-weight-regular);
	}

	.notifications :global(.mark-read:hover) {
		background-color: transparent;
		text-decoration: underline;
		text-underline-offset: 0.15em;
	}

	.notifications :global(.cursor-list > div > button) {
		min-block-size: var(--size-control-sm);
		padding-inline: var(--space-3);
		font-size: var(--font-size-sm);
	}

	.muted {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
