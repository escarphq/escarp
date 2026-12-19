<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { ChevronDown, LogOut, Settings, User } from '@lucide/svelte';
	import { tick } from 'svelte';
	import { afterNavigate } from '$app/navigation';
	import { resolve } from '$app/paths';
	import type { Account } from '#lib/features/auth/api.ts';
	import DefaultAvatar from '#lib/features/profiles/DefaultAvatar.svelte';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		account: Account;
		signingOut: boolean;
		onSignOut: () => void;
	}

	type FocusTarget = 'first' | 'last';

	let { account, signingOut, onSignOut }: Props = $props();

	const menuId = $props.id();

	let open = $state(false);
	let container = $state<HTMLDivElement>();
	let trigger = $state<HTMLButtonElement>();
	let menu = $state<HTMLDivElement>();

	afterNavigate(() => {
		open = false;
	});

	$effect(() => {
		if (!open) return;
		const closeOnOutsidePointer = (event: PointerEvent) => {
			if (event.target instanceof Node && container?.contains(event.target)) return;
			open = false;
		};
		document.addEventListener('pointerdown', closeOnOutsidePointer);
		return () => document.removeEventListener('pointerdown', closeOnOutsidePointer);
	});

	function listItems(): HTMLElement[] {
		return menu ? Array.from(menu.querySelectorAll<HTMLElement>('[role="menuitem"]')) : [];
	}

	async function openMenu(target: FocusTarget) {
		open = true;
		await tick();
		const items = listItems();
		(target === 'first' ? items[0] : items.at(-1))?.focus();
	}

	function closeMenu({ restoreFocus }: { restoreFocus: boolean }) {
		open = false;
		if (restoreFocus) trigger?.focus();
	}

	function toggleMenu() {
		if (open) closeMenu({ restoreFocus: false });
		else void openMenu('first');
	}

	function handleTriggerKeydown(event: KeyboardEvent) {
		if (event.key === 'ArrowDown') {
			event.preventDefault();
			void openMenu('first');
		} else if (event.key === 'ArrowUp') {
			event.preventDefault();
			void openMenu('last');
		}
	}

	function moveFocus(event: KeyboardEvent, offset: number) {
		event.preventDefault();
		const items = listItems();
		if (items.length === 0) return;
		const index = items.findIndex((item) => item === document.activeElement);
		items[(index + offset + items.length) % items.length]?.focus();
	}

	function handleMenuKeydown(event: KeyboardEvent) {
		const items = listItems();
		switch (event.key) {
			case 'ArrowDown':
				moveFocus(event, 1);
				break;
			case 'ArrowUp':
				moveFocus(event, -1);
				break;
			case 'Home':
				event.preventDefault();
				items[0]?.focus();
				break;
			case 'End':
				event.preventDefault();
				items.at(-1)?.focus();
				break;
			case 'Escape':
				event.preventDefault();
				closeMenu({ restoreFocus: true });
				break;
			case 'Tab':
				closeMenu({ restoreFocus: false });
				break;
		}
	}

	function signOut() {
		closeMenu({ restoreFocus: true });
		onSignOut();
	}
</script>

<div class="account-menu" bind:this={container}>
	<button
		bind:this={trigger}
		type="button"
		class="trigger"
		aria-label={m.account_menu_trigger({ username: account.username })}
		aria-haspopup="menu"
		aria-expanded={open}
		aria-controls={menuId}
		aria-busy={signingOut ? 'true' : undefined}
		onclick={toggleMenu}
		onkeydown={handleTriggerKeydown}
	>
		<DefaultAvatar username={account.username} displayName={account.displayName} />
		<span class="username">{account.username}</span>
		<ChevronDown class="chevron" aria-hidden="true" />
	</button>
	<div class="panel" hidden={!open}>
		<p class="identity">
			<span class="display-name">{account.displayName}</span>
			<span class="handle">@{account.username}</span>
		</p>
		<div
			bind:this={menu}
			id={menuId}
			class="menu"
			role="menu"
			aria-label={m.account_menu()}
			tabindex="-1"
			onkeydown={handleMenuKeydown}
		>
			<a
				role="menuitem"
				tabindex="-1"
				href={resolve('/@[username]', { username: account.username })}
			>
				<User class="item-icon" aria-hidden="true" />
				{m.account_profile()}
			</a>
			<a role="menuitem" tabindex="-1" href={resolve('/settings/profile')}>
				<Settings class="item-icon" aria-hidden="true" />
				{m.account_settings()}
			</a>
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
		border-color: var(--color-border);
		background-color: var(--color-surface-muted);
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
