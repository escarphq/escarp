<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import Eye from '@lucide/svelte/icons/eye';
	import Monitor from '@lucide/svelte/icons/monitor';
	import Redo2 from '@lucide/svelte/icons/redo-2';
	import Smartphone from '@lucide/svelte/icons/smartphone';
	import Tablet from '@lucide/svelte/icons/tablet';
	import Undo2 from '@lucide/svelte/icons/undo-2';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import brandMark from '#lib/assets/favicon.svg';
	import { resolveArticlePath } from '#lib/features/articles/address.ts';
	import type { Breakpoint } from '#lib/features/documents/types.ts';
	import { EDIT_ROUTES } from '../editor-routes.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import { tooltip } from '../ui/tooltip.ts';
	import IconButton from '../ui/IconButton.svelte';
	import MenuList from '../ui/MenuList.svelte';
	import Segmented from '../ui/Segmented.svelte';
	import AccountButton from './AccountButton.svelte';
	import DocumentTitle from './DocumentTitle.svelte';
	import { createMenus, describeRedo, describeUndo } from './menus.ts';
	import PublishButton from './PublishButton.svelte';
	import { switchEditor } from './switch-editor.ts';

	const session = getStudioSession();
	const { editor, commands } = session;

	const menus = createMenus(session, {
		newArticle: () => void goto(resolve('/studio/drafts/new')),
		editProfile: session.profile ? undefined : () => void goto(resolve('/studio/drafts/profile')),
		get viewPublished() {
			if (session.profile) {
				const { published, account } = session.profile;
				if (published?.visibility !== 'public') return undefined;
				const path = resolve('/@[username]', { username: account.username });
				return () => void window.open(path, '_blank', 'noopener');
			}
			const id = session.articleId;
			if (id === undefined) return undefined;
			return () => void window.open(resolveArticlePath({ slug: id }), '_blank', 'noopener');
		},
		openSimpleEditor: session.profile ? undefined : () => void switchEditor(session, EDIT_ROUTES),
		exitStudio: () => {
			if (session.profile) {
				const { username } = session.profile.account;
				void goto(resolve('/@[username]', { username }));
				return;
			}
			const id = session.articleId;
			void goto(id === undefined ? resolve('/') : resolveArticlePath({ slug: id }));
		}
	});

	const BREAKPOINT_OPTIONS = [
		{ value: 'wide', label: m.studio_breakpoint_wide(), icon: Monitor },
		{ value: 'medium', label: m.studio_breakpoint_medium(), icon: Tablet },
		{ value: 'compact', label: m.studio_breakpoint_compact(), icon: Smartphone }
	] as const satisfies readonly { value: Breakpoint; label: string; icon: typeof Monitor }[];

	let openMenuId = $state<string | undefined>();
	let anchor = $state({ x: 0, y: 0 });
	let focusFirst = $state(false);
	let menubar: HTMLElement | undefined = $state();
	let tabStopId = $state(menus[0].id);

	const openMenu = $derived(menus.find((menu) => menu.id === openMenuId));

	function open(id: string, focus: boolean) {
		const button = menubar?.querySelector<HTMLElement>(`[data-menu-id="${id}"]`);
		const rect = button?.getBoundingClientRect();
		if (!rect) return;
		anchor = { x: rect.left, y: rect.bottom + 2 };
		focusFirst = focus;
		openMenuId = id;
	}

	function close(returnFocus: boolean) {
		const id = openMenuId;
		openMenuId = undefined;
		if (returnFocus && id) {
			menubar?.querySelector<HTMLElement>(`[data-menu-id="${id}"]`)?.focus();
		}
	}

	function navigate(direction: -1 | 1) {
		const index = menus.findIndex((menu) => menu.id === openMenuId);
		const next = menus[(index + direction + menus.length) % menus.length];
		open(next.id, true);
	}

	function handleWindowPointerDown(event: PointerEvent) {
		if (openMenuId === undefined) return;
		const target = event.target;
		if (target instanceof Element && target.closest('[data-menubar-root]')) return;
		close(false);
	}

	function focusTrigger(id: string) {
		menubar?.querySelector<HTMLElement>(`[data-menu-id="${id}"]`)?.focus();
	}

	function handleTriggerKeydown(event: KeyboardEvent, id: string) {
		const index = menus.findIndex((menu) => menu.id === id);
		const moveTo = (target: number) => {
			const next = menus[(target + menus.length) % menus.length];
			if (openMenuId === undefined) focusTrigger(next.id);
			else open(next.id, true);
		};
		const handlers: Record<string, () => void> = {
			ArrowDown: () => open(id, true),
			Enter: () => open(id, true),
			' ': () => open(id, true),
			ArrowRight: () => moveTo(index + 1),
			ArrowLeft: () => moveTo(index - 1),
			Home: () => moveTo(0),
			End: () => moveTo(menus.length - 1)
		};
		const handler = handlers[event.key];
		if (!handler) return;
		event.preventDefault();
		handler();
	}
</script>

<svelte:window onpointerdown={handleWindowPointerDown} onblur={() => close(false)} />

<header class="menubar" data-menubar-root>
	<div class="start">
		<div class="brand">
			<img class="mark" src={brandMark} alt="" />
			<span class="product">{m.studio_menubar_product()}</span>
		</div>

		<nav class="menus" bind:this={menubar} aria-label={m.studio_menubar_product()}>
			<div role="menubar" aria-label={m.studio_menubar_label()} class="menu-row">
				{#each menus as menu (menu.id)}
					<button
						type="button"
						class={['menu-trigger', { open: openMenuId === menu.id }]}
						role="menuitem"
						aria-haspopup="menu"
						aria-expanded={openMenuId === menu.id}
						tabindex={tabStopId === menu.id ? 0 : -1}
						data-menu-id={menu.id}
						onfocus={() => (tabStopId = menu.id)}
						onpointerdown={(event) => {
							if (event.button !== 0) return;
							event.preventDefault();
							if (openMenuId === menu.id) close(false);
							else open(menu.id, false);
						}}
						onpointerenter={() => {
							if (openMenuId !== undefined && openMenuId !== menu.id) open(menu.id, false);
						}}
						onkeydown={(event) => handleTriggerKeydown(event, menu.id)}
					>
						{menu.label}
					</button>
				{/each}
			</div>
		</nav>

		<span class="divider" aria-hidden="true"></span>

		<div class="history">
			<IconButton
				icon={Undo2}
				label={describeUndo(editor.store.undoLabel)}
				shortcut={commands.shortcut('undo')}
				disabled={editor.store.undoLabel === undefined}
				reason={m.studio_menubar_nothing_to_undo()}
				onclick={() => commands.run('undo')}
			/>
			<IconButton
				icon={Redo2}
				label={describeRedo(editor.store.redoLabel)}
				shortcut={commands.shortcut('redo')}
				disabled={editor.store.redoLabel === undefined}
				reason={m.studio_menubar_nothing_to_redo()}
				onclick={() => commands.run('redo')}
			/>
		</div>
	</div>

	<div class="document">
		<DocumentTitle />
	</div>

	<div class="end">
		<div class="breakpoints">
			<Segmented
				label={m.studio_menu_breakpoint()}
				options={BREAKPOINT_OPTIONS}
				value={editor.breakpoint}
				iconOnly
				onchange={(breakpoint: Breakpoint) => session.setBreakpoint(breakpoint)}
			/>
		</div>
		<button
			type="button"
			class="preview"
			aria-pressed={editor.readerPreview}
			{@attach tooltip({
				label: m.studio_command_reader_preview(),
				shortcut: commands.shortcut('toggle-reader-preview'),
				detail: m.studio_menubar_preview_hint()
			})}
			onclick={() => commands.run('toggle-reader-preview')}
		>
			<Eye class="studio-icon" aria-hidden="true" />
			{m.studio_menubar_preview()}
		</button>
		<span class="divider" aria-hidden="true"></span>
		<PublishButton />
		<AccountButton />
	</div>

	{#if openMenu}
		<MenuList
			entries={openMenu.entries()}
			label={openMenu.label}
			x={anchor.x}
			y={anchor.y}
			{focusFirst}
			onclose={(reason) => close(reason !== 'select')}
			onnavigate={navigate}
		/>
	{/if}
</header>

<style>
	.menubar {
		display: grid;
		grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
		align-items: center;
		gap: var(--studio-gap-5);
		block-size: var(--studio-menubar-height);
		padding-inline: var(--studio-gap-4);
		border-block-end: 1px solid var(--studio-border);
		background-color: var(--studio-chrome);
	}

	.start,
	.end {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-3);
		min-inline-size: 0;
	}

	.end {
		justify-content: flex-end;
	}

	.brand {
		display: flex;
		flex: none;
		align-items: center;
		gap: var(--studio-gap-4);
		padding-inline: var(--studio-gap-2) var(--studio-gap-4);
	}

	.mark {
		inline-size: 1.25rem;
		block-size: 1.25rem;
	}

	.product {
		font-size: var(--studio-font-size-title);
		font-weight: var(--font-weight-semibold);
	}

	.menu-row {
		display: flex;
		align-items: center;
	}

	.menu-trigger {
		block-size: var(--studio-control-height);
		padding-inline: var(--studio-gap-4);
		border-radius: var(--studio-radius);
		color: var(--studio-text-muted);
	}

	.menu-trigger:hover,
	.menu-trigger.open {
		background-color: var(--studio-hover);
		color: var(--studio-text);
	}

	.history {
		display: flex;
		flex: none;
		gap: var(--studio-gap-1);
	}

	.document {
		display: flex;
		justify-content: center;
		min-inline-size: 0;
	}

	.breakpoints {
		flex: none;
		inline-size: 5.25rem;
	}

	.preview {
		display: inline-flex;
		flex: none;
		align-items: center;
		gap: var(--studio-gap-3);
		block-size: var(--studio-control-height);
		padding-inline: var(--studio-gap-3) var(--studio-gap-4);
		border-radius: var(--studio-radius);
		color: var(--studio-text-muted);
	}

	.preview:hover {
		background-color: var(--studio-hover);
		color: var(--studio-text);
	}

	.preview[aria-pressed='true'] {
		background-color: var(--studio-pressed);
		color: var(--studio-accent-text);
	}

	.divider {
		flex: none;
		inline-size: 1px;
		block-size: 1.125rem;
		margin-inline: var(--studio-gap-2);
		background-color: var(--studio-border-strong);
	}
</style>
