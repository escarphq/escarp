<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import X from '@lucide/svelte/icons/x';
	import { afterNavigate } from '$app/navigation';
	import { resolve } from '$app/paths';
	import LanguageMenu from '#lib/components/ui/LanguageMenu.svelte';
	import ThemeSelector from '#lib/components/ui/ThemeSelector.svelte';
	import Wordmark from '#lib/components/ui/Wordmark.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { getConsoleAccess } from '#lib/features/console/console-access.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { getThemePreference } from '#lib/styles/theme-preference.svelte.ts';
	import type { ThemePreference } from '#lib/styles/theme.ts';
	import AccountLinks from './AccountLinks.svelte';
	import IconButton from './IconButton.svelte';
	import SiteNavigation from './SiteNavigation.svelte';

	interface Props {
		id: string;
		trigger?: HTMLElement;
		open?: boolean;
	}

	const MOBILE_QUERY = '(width < 48rem)';

	let { id, trigger, open = $bindable(false) }: Props = $props();

	const session = getAccountSession();
	const access = getConsoleAccess();
	const theme = getThemePreference();

	let dialog = $state<HTMLDialogElement>();
	let modal = $state(false);

	$effect(() => {
		if (open && session.account) void access.ensure(session.account.id);
	});

	$effect(() => {
		if (!dialog) return;
		if (open && !dialog.open) {
			modal = matchMedia(MOBILE_QUERY).matches;
			if (modal) dialog.showModal();
			else dialog.show();
		}
		if (!open && dialog.open) dialog.close();
	});

	$effect(() => {
		if (!open) return;
		const query = matchMedia(MOBILE_QUERY);
		const closeOnLayoutChange = () => (open = false);
		query.addEventListener('change', closeOnLayoutChange);
		return () => query.removeEventListener('change', closeOnLayoutChange);
	});

	$effect(() => {
		if (!open || modal) return;
		const closeOnOutsidePointer = (event: PointerEvent) => {
			if (!(event.target instanceof Node) || isInside(event.target)) return;
			open = false;
		};
		const closeOnFocusLeaving = (event: FocusEvent) => {
			if (event.target instanceof Node && !isInside(event.target)) open = false;
		};
		const closeOnEscape = (event: KeyboardEvent) => {
			if (event.key !== 'Escape') return;
			event.preventDefault();
			open = false;
			trigger?.focus();
		};
		document.addEventListener('pointerdown', closeOnOutsidePointer);
		document.addEventListener('keydown', closeOnEscape);
		document.addEventListener('focusin', closeOnFocusLeaving);
		return () => {
			document.removeEventListener('pointerdown', closeOnOutsidePointer);
			document.removeEventListener('keydown', closeOnEscape);
			document.removeEventListener('focusin', closeOnFocusLeaving);
		};
	});

	afterNavigate(() => {
		open = false;
	});

	function isInside(node: Node): boolean {
		return Boolean(dialog?.contains(node) || trigger?.contains(node));
	}

	function closeOnBackdropClick(event: MouseEvent) {
		if (event.target === dialog) open = false;
	}

	function closeOnLinkActivation(event: MouseEvent) {
		if (event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) {
			return;
		}
		if (event.target instanceof Element && event.target.closest('a')) open = false;
	}

	function selectTheme(preference: ThemePreference) {
		theme.select(preference);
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
		<div class="top">
			<IconButton label={m.navigation_close_menu()} onclick={() => (open = false)}>
				<X aria-hidden="true" />
			</IconButton>
			<a
				class="drawer-brand"
				href={resolve('/')}
				aria-label={m.navigation_home()}
				data-sveltekit-preload-data="tap"
			>
				<Wordmark aria-hidden="true" />
			</a>
		</div>
		<SiteNavigation />
		<div class="drawer-account"><AccountLinks layout="list" /></div>
		{#if modal}
			<div class="preferences">
				<LanguageMenu />
				<ThemeSelector value={theme.current} onchange={selectTheme} />
			</div>
		{/if}
	</div>
</dialog>

<style>
	dialog {
		margin: 0;
		padding: 0;
		border: var(--border-width-thin) solid var(--color-border);
		background-color: var(--color-surface);
		color: var(--color-text);
	}

	dialog:not(:modal) {
		position: absolute;
		inset-block-start: calc(100% + (var(--size-header) - var(--size-control)) / 2 + var(--space-1));
		inset-inline: calc(
				(var(--size-control) - var(--size-icon-lg)) / 2 - var(--space-4) - var(--border-width-thin)
			)
			auto;
		z-index: var(--layer-overlay);
		inline-size: calc(
			var(--size-margin-column) + 2 * var(--space-4) + 2 * var(--border-width-thin)
		);
		max-inline-size: calc(100vw - 2 * var(--space-5));
		max-block-size: calc(100dvh - var(--size-header) - var(--space-5));
		overflow-y: auto;
		overscroll-behavior: contain;
		border-radius: var(--radius-lg);
		box-shadow: var(--shadow-md);
	}

	dialog:not(:modal) .panel {
		padding: var(--space-4);
	}

	dialog:not(:modal) :is(.top, .drawer-account) {
		display: none;
	}

	dialog:modal {
		inset-block: 0;
		inset-inline: 0 auto;
		inline-size: min(var(--size-drawer), calc(100vw - var(--space-6)));
		max-inline-size: none;
		block-size: 100dvh;
		max-block-size: none;
		border-block: none;
		border-inline-start: none;
		background-color: var(--color-background);
		overscroll-behavior: contain;
	}

	dialog::backdrop {
		background-color: var(--color-backdrop);
	}

	.panel {
		display: grid;
		align-content: start;
		gap: var(--space-5);
		min-block-size: 100%;
		padding: 0 var(--space-4) var(--space-5);
	}

	.top {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		block-size: var(--size-header);
		margin-inline-start: calc((var(--size-icon-lg) - var(--size-control)) / 2);
	}

	.top :global(.icon-button) {
		color: var(--color-text);
	}

	.top :global(.icon-button svg) {
		inline-size: var(--size-icon-lg);
		block-size: var(--size-icon-lg);
	}

	.drawer-brand {
		display: flex;
		min-inline-size: 0;
		color: var(--color-text);
		font-size: 2rem;
	}

	.drawer-account,
	.preferences {
		padding-block-start: var(--space-4);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.drawer-account :global(:is(a, button)) {
		font-size: var(--font-size-sm);
	}

	.drawer-account :global(.account-action) {
		min-block-size: var(--size-control-sm);
		font-weight: var(--font-weight-regular);
	}

	.preferences :global(.language-menu) {
		margin-inline-start: calc(-1 * (var(--tool-padding) + var(--border-width-thin)));
	}

	.preferences {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		margin-block-start: auto;
	}
</style>
