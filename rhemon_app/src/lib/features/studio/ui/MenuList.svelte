<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import { tick } from 'svelte';
	import MenuList from './MenuList.svelte';
	import { nextInteractiveIndex, type MenuEntry, type MenuSubmenu } from './menu.ts';
	import { tooltip } from './tooltip.ts';

	export type MenuCloseReason = 'escape' | 'select' | 'back';

	interface Props {
		entries: readonly MenuEntry[];
		label: string;
		x: number;
		y: number;
		alignRight?: number;
		alignBottom?: number;
		level?: number;
		focusFirst?: boolean;
		onclose: (reason: MenuCloseReason) => void;
		onnavigate?: (direction: -1 | 1) => void;
	}

	const VIEWPORT_MARGIN = 4;
	const SUBMENU_OFFSET = 2;

	let {
		entries,
		label,
		x,
		y,
		alignRight,
		alignBottom,
		level = 0,
		focusFirst = false,
		onclose,
		onnavigate
	}: Props = $props();

	let element: HTMLDivElement | undefined = $state();
	let activeIndex = $state(-1);
	let openSubmenuId = $state<string | undefined>();
	let submenuAnchor = $state({ x: 0, y: 0, alignRight: 0 });
	let position = $state({ left: 0, top: 0 });

	const openSubmenu = $derived(
		entries.find(
			(entry): entry is MenuSubmenu => entry.kind === 'submenu' && entry.id === openSubmenuId
		)
	);

	$effect(() => {
		if (!element) return;
		const { width, height } = element.getBoundingClientRect();
		const overflowsRight = x + width > innerWidth - VIEWPORT_MARGIN;
		const left =
			overflowsRight && alignRight !== undefined
				? alignRight - width
				: Math.min(x, innerWidth - width - VIEWPORT_MARGIN);
		const top = alignBottom === undefined ? y : alignBottom - height;
		position = {
			left: Math.max(left, VIEWPORT_MARGIN),
			top: Math.max(Math.min(top, innerHeight - height - VIEWPORT_MARGIN), VIEWPORT_MARGIN)
		};
	});

	$effect(() => {
		if (!focusFirst) {
			element?.focus();
			return;
		}
		activeIndex = nextInteractiveIndex(entries, -1, 1);
	});

	$effect(() => {
		if (activeIndex < 0 || !element) return;
		element.querySelector<HTMLElement>(`[data-menu-index="${activeIndex}"]`)?.focus();
	});

	async function openSubmenuAt(index: number, focus: boolean) {
		const entry = entries[index];
		if (entry?.kind !== 'submenu') return;
		const item = element?.querySelector<HTMLElement>(`[data-menu-index="${index}"]`);
		const rect = item?.getBoundingClientRect();
		if (!rect) return;
		submenuAnchor = {
			x: rect.right + SUBMENU_OFFSET,
			y: rect.top - SUBMENU_OFFSET * 2,
			alignRight: rect.left - SUBMENU_OFFSET
		};
		openSubmenuId = entry.id;
		submenuFocus = focus;
		await tick();
	}

	let submenuFocus = $state(false);

	function activate(index: number) {
		const entry = entries[index];
		if (!entry || entry.kind === 'separator') return;
		if (entry.kind === 'submenu') {
			void openSubmenuAt(index, true);
			return;
		}
		if (entry.disabled) return;
		onclose('select');
		entry.run();
	}

	function handleKeydown(event: KeyboardEvent) {
		if (openSubmenuId !== undefined) return;
		const handlers: Record<string, () => void> = {
			ArrowDown: () => (activeIndex = nextInteractiveIndex(entries, activeIndex, 1)),
			ArrowUp: () =>
				(activeIndex = nextInteractiveIndex(
					entries,
					activeIndex < 0 ? entries.length : activeIndex,
					-1
				)),
			Home: () => (activeIndex = nextInteractiveIndex(entries, -1, 1)),
			End: () => (activeIndex = nextInteractiveIndex(entries, entries.length, -1)),
			Enter: () => activate(activeIndex),
			' ': () => activate(activeIndex),
			Escape: () => onclose('escape'),
			Tab: () => onclose('escape'),
			ArrowRight: () => {
				if (entries[activeIndex]?.kind === 'submenu') void openSubmenuAt(activeIndex, true);
				else onnavigate?.(1);
			},
			ArrowLeft: () => {
				if (level > 0) onclose('back');
				else onnavigate?.(-1);
			}
		};
		const handler = handlers[event.key];
		if (!handler) return;
		event.preventDefault();
		event.stopPropagation();
		handler();
	}

	function closeSubmenu(reason: MenuCloseReason) {
		const index = entries.findIndex((entry) => entry.id === openSubmenuId);
		openSubmenuId = undefined;
		if (reason === 'select') {
			onclose('select');
			return;
		}
		activeIndex = index;
	}
</script>

<div
	bind:this={element}
	class="menu"
	role="menu"
	aria-label={label}
	tabindex="-1"
	style:left="{position.left}px"
	style:top="{position.top}px"
	onkeydown={handleKeydown}
	oncontextmenu={(event) => event.preventDefault()}
>
	{#each entries as entry, index (entry.id)}
		{#if entry.kind === 'separator'}
			<div class="separator" role="separator"></div>
		{:else if entry.kind === 'submenu'}
			<button
				type="button"
				class={['item', { open: openSubmenuId === entry.id }]}
				role="menuitem"
				aria-haspopup="menu"
				aria-expanded={openSubmenuId === entry.id}
				tabindex="-1"
				data-menu-index={index}
				onpointerenter={() => {
					activeIndex = index;
					void openSubmenuAt(index, false);
				}}
				onclick={() => activate(index)}
			>
				<span class="lead">
					{#if entry.icon}
						<entry.icon class="studio-icon" aria-hidden="true" />
					{/if}
				</span>
				<span class="label">{entry.label}</span>
				<ChevronRight class="studio-icon chevron" aria-hidden="true" />
			</button>
		{:else}
			<button
				type="button"
				class="item"
				role={entry.checked === undefined ? 'menuitem' : 'menuitemcheckbox'}
				aria-checked={entry.checked}
				aria-disabled={entry.disabled || undefined}
				aria-keyshortcuts={entry.shortcut}
				tabindex="-1"
				data-menu-index={index}
				{@attach tooltip(entry.disabled ? entry.reason : undefined, 'right')}
				onpointerenter={() => {
					activeIndex = index;
					openSubmenuId = undefined;
				}}
				onclick={() => activate(index)}
			>
				<span class="lead">
					{#if entry.checked}
						<Check class="studio-icon" aria-hidden="true" />
					{:else if entry.icon}
						<entry.icon class="studio-icon" aria-hidden="true" />
					{/if}
				</span>
				<span class="label">{entry.label}</span>
				{#if entry.shortcut}
					<kbd class="shortcut">{entry.shortcut}</kbd>
				{/if}
			</button>
		{/if}
	{/each}
</div>

{#if openSubmenu}
	<MenuList
		entries={openSubmenu.entries}
		label={openSubmenu.label}
		x={submenuAnchor.x}
		y={submenuAnchor.y}
		alignRight={submenuAnchor.alignRight}
		level={level + 1}
		focusFirst={submenuFocus}
		onclose={closeSubmenu}
	/>
{/if}

<style>
	.menu {
		position: fixed;
		z-index: var(--studio-layer-menu);
		display: flex;
		flex-direction: column;
		min-inline-size: var(--studio-menu-min-width);
		padding: var(--studio-gap-2);
		border-radius: var(--studio-radius-lg);
		background-color: var(--studio-raised);
		box-shadow: var(--studio-shadow-menu);
		outline: none;
	}

	.item {
		display: grid;
		grid-template-columns: var(--studio-icon-size) 1fr auto;
		align-items: center;
		gap: var(--studio-gap-4);
		block-size: var(--studio-control-height);
		padding-inline: var(--studio-gap-3) var(--studio-gap-4);
		border-radius: var(--studio-radius);
		text-align: start;
		white-space: nowrap;
		outline: none;
	}

	.item:focus,
	.item.open {
		background-color: var(--studio-pressed);
		color: var(--studio-text);
	}

	.item[aria-disabled] {
		color: var(--studio-text-disabled);
	}

	.item[aria-disabled]:focus {
		background-color: var(--studio-hover);
		color: var(--studio-text-disabled);
	}

	.lead {
		display: grid;
		place-items: center;
		inline-size: var(--studio-icon-size);
	}

	.lead :global(.studio-icon) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
	}

	.shortcut {
		padding-inline-start: var(--studio-gap-6);
		color: var(--studio-text-subtle);
		font-family: inherit;
		font-size: var(--studio-font-size-sm);
	}

	.item:focus .shortcut {
		color: var(--studio-text-muted);
	}

	.item :global(.chevron) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
		justify-self: end;
		opacity: 0.7;
	}

	.separator {
		block-size: 1px;
		margin: var(--studio-gap-2) calc(-1 * var(--studio-gap-2));
		background-color: var(--studio-border-strong);
	}
</style>
