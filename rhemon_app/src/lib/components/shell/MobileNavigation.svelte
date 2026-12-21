<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { X } from '@lucide/svelte';
	import { afterNavigate } from '$app/navigation';
	import { resolve } from '$app/paths';
	import Wordmark from '#lib/components/ui/Wordmark.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { getConsoleAccess } from '#lib/features/console/console-access.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import AccountLinks from './AccountLinks.svelte';
	import IconButton from './IconButton.svelte';
	import NavigationList from './NavigationList.svelte';

	interface Props {
		id: string;
		open?: boolean;
	}

	const DESKTOP_QUERY = '(min-width: 48rem)';

	let { id, open = $bindable(false) }: Props = $props();

	const session = getAccountSession();
	const access = getConsoleAccess();

	let dialog = $state<HTMLDialogElement>();

	$effect(() => {
		if (open && session.account) void access.ensure(session.account.id);
	});

	$effect(() => {
		if (!dialog) return;
		if (open && !dialog.open) dialog.showModal();
		if (!open && dialog.open) dialog.close();
	});

	$effect(() => {
		const query = matchMedia(DESKTOP_QUERY);
		const closeOnDesktop = (event: MediaQueryListEvent) => {
			if (event.matches) open = false;
		};
		query.addEventListener('change', closeOnDesktop);
		return () => query.removeEventListener('change', closeOnDesktop);
	});

	afterNavigate(() => {
		open = false;
	});

	function closeOnBackdropClick(event: MouseEvent) {
		if (event.target === dialog) open = false;
	}

	function closeOnLinkActivation(event: MouseEvent) {
		if (event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) {
			return;
		}
		if (event.target instanceof Element && event.target.closest('a')) open = false;
	}
</script>

<dialog
	{id}
	bind:this={dialog}
	aria-label={m.navigation_menu()}
	onclose={() => (open = false)}
	onclick={closeOnBackdropClick}
>
	<div class="panel" onclick={closeOnLinkActivation} role="presentation">
		<div class="header">
			<a class="brand" href={resolve('/')} aria-label={m.navigation_home()}>
				<Wordmark aria-hidden="true" />
			</a>
			<IconButton label={m.navigation_close_menu()} onclick={() => (open = false)}>
				<X aria-hidden="true" />
			</IconButton>
		</div>
		<nav class="navigation" aria-label={m.navigation_main()}>
			<NavigationList layout="list" />
		</nav>
		<div class="footer">
			<AccountLinks layout="list" />
		</div>
	</div>
</dialog>

<style>
	dialog {
		margin: 0;
		padding: 0;
		inset-block: 0;
		inset-inline: auto 0;
		inline-size: min(var(--size-drawer), calc(100vw - var(--space-6)));
		max-inline-size: none;
		block-size: 100dvh;
		max-block-size: none;
		border: none;
		border-inline-start: var(--border-width-thin) solid var(--color-border);
		background-color: var(--color-background);
		color: var(--color-text);
		overflow: visible;
		transition:
			translate var(--duration-normal) var(--easing-standard),
			opacity var(--duration-normal) var(--easing-standard);
	}

	dialog::backdrop {
		background-color: var(--color-backdrop);
	}

	dialog[open] {
		display: block;
	}

	@starting-style {
		dialog[open] {
			translate: var(--space-5) 0;
			opacity: 0;
		}
	}

	.panel {
		display: flex;
		flex-direction: column;
		block-size: 100%;
		overflow-y: auto;
		overscroll-behavior: contain;
	}

	.header {
		position: sticky;
		inset-block-start: 0;
		z-index: var(--layer-header);
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex: none;
		block-size: var(--size-header);
		padding-inline: var(--space-4)
			calc(var(--space-4) + (var(--size-icon) - var(--size-control)) / 2);
		border-block-end: var(--border-width-thin) solid var(--color-border);
		background-color: var(--color-background);
	}

	.header :global(.icon-button) {
		color: var(--color-text);
	}

	.header :global(.icon-button svg) {
		inline-size: var(--size-icon-lg);
		block-size: var(--size-icon-lg);
	}

	.brand {
		color: var(--color-text);
		font-size: var(--font-size-3xl);
	}

	.navigation {
		flex: 1 0 auto;
		padding: var(--space-3) var(--space-1);
	}

	.footer {
		flex: none;
		padding: var(--space-4);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}
</style>
