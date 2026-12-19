<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { LogOut, Settings, User } from '@lucide/svelte';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import DefaultAvatar from '#lib/features/profiles/DefaultAvatar.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import AccountMenu from './AccountMenu.svelte';

	interface Props {
		layout?: 'bar' | 'list';
	}

	let { layout = 'bar' }: Props = $props();

	const session = getAccountSession();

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
			<DefaultAvatar
				username={session.account.username}
				displayName={session.account.displayName}
			/>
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
		<a
			class="account-action"
			href={resolve('/settings/profile')}
			aria-current={page.route.id?.startsWith('/settings') ? 'page' : undefined}
		>
			<Settings class="account-icon" aria-hidden="true" />
			{m.account_settings()}
		</a>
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
		<a class="sign-in" href={resolve('/login')}>{m.account_sign_in()}</a>
		<a class="outlined" href={resolve('/register')}>{m.account_create()}</a>
	</div>
{/if}

<style>
	.account-links {
		display: flex;
		align-items: center;
		gap: var(--space-4);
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
		block-size: var(--size-control-sm);
		color: var(--color-text);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
		text-decoration: none;
		white-space: nowrap;
	}

	.sign-in:hover {
		color: var(--color-text);
		text-decoration: underline;
	}

	.outlined {
		padding-inline: var(--space-3);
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
		block-size: var(--size-control);
		font-size: var(--font-size-md);
	}

	.list .sign-in {
		justify-content: flex-start;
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
		padding: 0;
		border: 0;
		background-color: transparent;
		cursor: pointer;
	}

	.account-action:hover {
		color: var(--color-text);
		text-decoration: underline;
	}

	.account-action :global(.account-icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		color: var(--color-text-muted);
	}
</style>
