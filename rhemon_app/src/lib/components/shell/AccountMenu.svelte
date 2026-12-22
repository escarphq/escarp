<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import {
		Bell,
		ChevronDown,
		Eye,
		FilePlus,
		LogOut,
		Settings,
		ShieldCheck,
		User
	} from '@lucide/svelte';
	import { RHEMON_STUDIO_ENABLED } from '$app/env/public';
	import { resolve } from '$app/paths';
	import { Menu } from '#lib/components/ui/menu.svelte.ts';
	import type { Account } from '#lib/features/auth/api.ts';
	import { getConsoleAccess } from '#lib/features/console/console-access.svelte.ts';
	import { getUnreadNotifications } from '#lib/features/notifications/unread-notifications.svelte.ts';
	import UnreadCount from '#lib/features/notifications/UnreadCount.svelte';
	import DefaultAvatar from '#lib/features/profiles/DefaultAvatar.svelte';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		account: Account;
		signingOut: boolean;
		onSignOut: () => void;
	}

	let { account, signingOut, onSignOut }: Props = $props();

	const menuId = $props.id();
	const menu = new Menu();
	const access = getConsoleAccess();
	const unread = getUnreadNotifications();

	const triggerLabel = $derived(
		unread.count === null
			? m.account_menu_trigger({ username: account.username })
			: m.account_menu_trigger_unread({ username: account.username, count: unread.count })
	);

	$effect(() => {
		if (menu.open) void access.ensure(account.id);
	});

	function signOut() {
		menu.close({ restoreFocus: true });
		onSignOut();
	}
</script>

<div class="account-menu" bind:this={menu.container}>
	<button
		bind:this={menu.trigger}
		type="button"
		class="trigger"
		aria-label={triggerLabel}
		aria-haspopup="menu"
		aria-expanded={menu.open}
		aria-controls={menuId}
		aria-busy={signingOut ? 'true' : undefined}
		onclick={menu.toggle}
		onkeydown={menu.handleTriggerKeydown}
	>
		<span class="avatar-frame">
			<DefaultAvatar color={account.defaultAvatarColor} />
			{#if unread.count !== null}
				<span class="unread-indicator"></span>
			{/if}
		</span>
		<span class="username">{account.username}</span>
		<ChevronDown class="chevron" aria-hidden="true" />
	</button>
	<div class="panel" hidden={!menu.open}>
		<p class="identity">
			<span class="display-name">{account.displayName}</span>
			<span class="handle">@{account.username}</span>
		</p>
		<div
			bind:this={menu.list}
			id={menuId}
			class="menu"
			role="menu"
			aria-label={m.account_menu()}
			tabindex="-1"
			onkeydown={menu.handleListKeydown}
		>
			<a
				role="menuitem"
				tabindex="-1"
				href={resolve('/@[username]', { username: account.username })}
			>
				<User class="item-icon" aria-hidden="true" />
				{m.account_profile()}
			</a>
			{#if unread.available}
				<a role="menuitem" tabindex="-1" href={resolve('/notifications')}>
					<Bell class="item-icon" aria-hidden="true" />
					{m.account_notifications()}
					{#if unread.count !== null}
						<UnreadCount count={unread.count} />
					{/if}
				</a>
				<a role="menuitem" tabindex="-1" href={resolve('/watchlist')}>
					<Eye class="item-icon" aria-hidden="true" />
					{m.account_watchlist()}
				</a>
			{/if}
			{#if RHEMON_STUDIO_ENABLED}
				<a role="menuitem" tabindex="-1" href={resolve('/edit/drafts/new')}>
					<FilePlus class="item-icon" aria-hidden="true" />
					{m.account_create_article()}
				</a>
			{/if}
			<a role="menuitem" tabindex="-1" href={resolve('/settings/profile')}>
				<Settings class="item-icon" aria-hidden="true" />
				{m.account_settings()}
			</a>
			{#if access.sections.length > 0}
				<a role="menuitem" tabindex="-1" href={resolve('/console')}>
					<ShieldCheck class="item-icon" aria-hidden="true" />
					{m.account_console()}
				</a>
			{/if}
			<button
				role="menuitem"
				tabindex="-1"
				type="button"
				aria-disabled={signingOut ? 'true' : undefined}
				onclick={signOut}
			>
				<LogOut class="item-icon" aria-hidden="true" />
				{signingOut ? m.account_signing_out() : m.account_sign_out()}
			</button>
		</div>
	</div>
</div>

<style>
	.account-menu {
		position: relative;
	}

	.trigger {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		max-inline-size: var(--size-account-name);
		block-size: var(--size-control);
		margin-inline-end: var(--chrome-end-overhang, 0);
		padding-inline: var(--space-1) var(--space-2);
		border: var(--border-width-thin) solid transparent;
		border-radius: var(--radius-full);
		background-color: transparent;
		color: var(--color-text);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
		cursor: pointer;
		transition:
			background-color var(--duration-fast) var(--easing-standard),
			border-color var(--duration-fast) var(--easing-standard);
	}

	.trigger:hover,
	.trigger[aria-expanded='true'] {
		border-color: var(--chrome-hover-border, var(--color-border));
		background-color: var(--chrome-hover-background, var(--color-surface-muted));
	}

	.trigger:hover .username {
		text-decoration: var(--chrome-hover-decoration, none);
	}

	.avatar-frame {
		position: relative;
		display: inline-flex;
		flex: none;
	}

	.unread-indicator {
		position: absolute;
		inset-block-start: 0;
		inset-inline-end: 0;
		inline-size: var(--space-3);
		block-size: var(--space-3);
		border: var(--border-width-thick) solid var(--color-background);
		border-radius: var(--radius-full);
		background-color: var(--color-brand-text);
	}

	.username {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.trigger :global(.chevron) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		color: var(--color-text-muted);
		transition: rotate var(--duration-fast) var(--easing-standard);
	}

	.trigger[aria-expanded='true'] :global(.chevron) {
		rotate: 180deg;
	}

	@media (forced-colors: active) {
		.unread-indicator {
			background-color: Highlight;
			forced-color-adjust: none;
		}
	}

	.panel {
		position: absolute;
		inset-block-start: calc(100% + var(--space-2));
		inset-inline-end: 0;
		z-index: var(--layer-overlay);
		min-inline-size: var(--size-account-menu);
		padding-block: var(--space-1);
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		box-shadow: var(--shadow-md);
	}

	.panel[hidden] {
		display: none;
	}

	.menu {
		display: grid;
	}

	.identity {
		display: grid;
		gap: var(--space-1);
		padding: var(--space-2) var(--space-3) var(--space-3);
		margin-block-end: var(--space-1);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	.display-name {
		overflow: hidden;
		font-weight: var(--font-weight-semibold);
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.handle {
		overflow: hidden;
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	[role='menuitem'] {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		min-block-size: var(--size-control);
		padding-inline: var(--space-3);
		border: 0;
		background-color: transparent;
		color: var(--color-text);
		font: inherit;
		font-size: var(--font-size-sm);
		text-align: start;
		text-decoration: none;
		cursor: pointer;
	}

	[role='menuitem']:hover,
	[role='menuitem']:focus-visible {
		background-color: var(--color-surface-muted);
		color: var(--color-text);
	}

	[role='menuitem']:focus-visible {
		outline-offset: calc(-1 * var(--border-width-thick));
	}

	[role='menuitem'][aria-disabled='true'] {
		cursor: progress;
	}

	.panel :global(.item-icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		color: var(--color-text-muted);
	}
</style>
