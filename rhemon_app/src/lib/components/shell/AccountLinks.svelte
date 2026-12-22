<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { Bell, Eye, FilePlus, LogOut, Settings, ShieldCheck, User } from '@lucide/svelte';
	import { RHEMON_STUDIO_ENABLED } from '$app/env/public';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { getConsoleAccess } from '#lib/features/console/console-access.svelte.ts';
	import { getUnreadNotifications } from '#lib/features/notifications/unread-notifications.svelte.ts';
	import UnreadCount from '#lib/features/notifications/UnreadCount.svelte';
	import DefaultAvatar from '#lib/features/profiles/DefaultAvatar.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import AccountMenu from './AccountMenu.svelte';

	interface Props {
		layout?: 'bar' | 'list';
	}

	let { layout = 'bar' }: Props = $props();

	const session = getAccountSession();
	const access = getConsoleAccess();
	const unread = getUnreadNotifications();

	async function signOut() {
		if (session.signingOut) return;
		const result = await session.signOut();
		if (!result.ok) console.error('Signing out failed.', result.failure);
	}
</script>

{#if session.status === 'signed-in' && session.account && layout === 'bar'}
	<AccountMenu account={session.account} signingOut={session.signingOut} onSignOut={signOut} />
{:else if session.status === 'signed-in' && session.account}
	<div class="account-links list">
		<p class="identity">
			<DefaultAvatar color={session.account.defaultAvatarColor} />
			<span class="names">
				<span class="display-name">{session.account.displayName}</span>
				<span class="handle">@{session.account.username}</span>
			</span>
		</p>
		<a
			class="account-action"
			href={resolve('/@[username]', { username: session.account.username })}
			aria-current={page.route.id === '/@[username]' &&
			page.params.username === session.account.username
				? 'page'
				: undefined}
		>
			<User class="account-icon" aria-hidden="true" />
			{m.account_profile()}
		</a>
		{#if unread.available}
			<a
				class="account-action"
				href={resolve('/notifications')}
				aria-current={page.route.id === '/notifications' ? 'page' : undefined}
			>
				<Bell class="account-icon" aria-hidden="true" />
				{m.account_notifications()}
				{#if unread.count !== null}
					<UnreadCount count={unread.count} />
				{/if}
			</a>
			<a
				class="account-action"
				href={resolve('/watchlist')}
				aria-current={page.route.id === '/watchlist' ? 'page' : undefined}
			>
				<Eye class="account-icon" aria-hidden="true" />
				{m.account_watchlist()}
			</a>
		{/if}
		{#if RHEMON_STUDIO_ENABLED}
			<a class="account-action" href={resolve('/edit/drafts/new')}>
				<FilePlus class="account-icon" aria-hidden="true" />
				{m.account_create_article()}
			</a>
		{/if}
		<a
			class="account-action"
			href={resolve('/settings/profile')}
			aria-current={page.route.id?.startsWith('/settings') ? 'page' : undefined}
		>
			<Settings class="account-icon" aria-hidden="true" />
			{m.account_settings()}
		</a>
		{#if access.sections.length > 0}
			<a
				class="account-action"
				href={resolve('/console')}
				aria-current={page.route.id?.startsWith('/console') ? 'page' : undefined}
			>
				<ShieldCheck class="account-icon" aria-hidden="true" />
				{m.account_console()}
			</a>
		{/if}
		<button
			type="button"
			class="account-action"
			aria-disabled={session.signingOut ? 'true' : undefined}
			onclick={signOut}
		>
			<LogOut class="account-icon" aria-hidden="true" />
			{session.signingOut ? m.account_signing_out() : m.account_sign_out()}
		</button>
	</div>
{:else}
	<div
		class={['account-links', layout, { pending: session.status === 'unknown' }]}
		inert={session.status === 'unknown'}
	>
		<a class={['sign-in', { outlined: layout === 'list' }]} href={resolve('/login')}>
			{m.account_sign_in()}
		</a>
		<a class={layout === 'list' ? 'filled' : 'outlined'} href={resolve('/register')}>
			{m.account_create()}
		</a>
	</div>
{/if}

<style>
	.account-links {
		display: flex;
		align-items: center;
		gap: var(--space-1);
	}

	.pending {
		visibility: hidden;
	}

	.list {
		flex-direction: column;
		align-items: stretch;
		gap: var(--space-2);
	}

	a,
	button {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		block-size: var(--size-control);
		padding-inline: var(--space-4);
		border-radius: var(--radius-md);
		color: var(--color-text);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
		text-decoration: none;
		white-space: nowrap;
	}

	.sign-in {
		border: var(--border-width-thin) solid transparent;
		transition:
			background-color var(--duration-fast) var(--easing-standard),
			border-color var(--duration-fast) var(--easing-standard);
	}

	.sign-in:hover {
		border-color: var(--chrome-hover-border, var(--color-border));
		background-color: var(--chrome-hover-background, var(--color-surface-muted));
		color: var(--color-text);
		text-decoration: var(--chrome-hover-decoration, none);
	}

	.sign-in.outlined {
		border-color: var(--sign-in-list-border, var(--color-control-border));
	}

	.filled {
		border: var(--border-width-thin) solid var(--register-border, transparent);
		background-color: var(--register-background, var(--color-action));
		color: var(--register-color, var(--color-on-action));
		transition: background-color var(--duration-fast) var(--easing-standard);
	}

	.filled:hover {
		background-color: var(--register-hover-background, var(--color-action-hover));
		color: var(--register-color, var(--color-on-action));
	}

	.outlined {
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-md);
		background-color: transparent;
		cursor: pointer;
		transition: border-color var(--duration-fast) var(--easing-standard);
	}

	.outlined:hover {
		border-color: var(--color-text);
		color: var(--color-text);
	}

	button[aria-disabled='true'] {
		cursor: progress;
	}

	.list a,
	.list button {
		block-size: auto;
		min-block-size: var(--size-control);
		padding-block: var(--space-1);
		font-size: var(--font-size-md);
		text-align: center;
		white-space: normal;
	}

	.identity {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		margin-block-end: var(--space-2);
		min-inline-size: 0;
	}

	.names {
		display: grid;
		min-inline-size: 0;
	}

	.display-name,
	.handle {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.display-name {
		font-weight: var(--font-weight-semibold);
	}

	.handle {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.account-action {
		justify-content: flex-start;
		gap: var(--space-3);
		margin-inline: calc(-1 * var(--space-3));
		padding-inline: calc(var(--space-3) - var(--border-width-thin));
		border: var(--border-width-thin) solid transparent;
		background-color: transparent;
		cursor: pointer;
		transition:
			background-color var(--duration-fast) var(--easing-standard),
			border-color var(--duration-fast) var(--easing-standard);
	}

	.list .account-action {
		text-align: start;
	}

	.account-action:hover,
	.account-action[aria-current] {
		background-color: var(--color-surface-muted);
		color: var(--color-text);
	}

	.account-action:hover {
		border-color: var(--color-border);
	}

	.account-action :global(.account-icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		color: var(--color-text-muted);
	}

	.account-action[aria-current] :global(.account-icon) {
		color: var(--color-brand-text);
	}

	@media (forced-colors: active) {
		.account-action[aria-current] {
			border-color: Highlight;
		}
	}
</style>
