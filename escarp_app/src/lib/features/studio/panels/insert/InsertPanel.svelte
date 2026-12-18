<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getStudioSession } from '../../session/studio-session.svelte.ts';
	import { tooltip } from '../../ui/tooltip.ts';
	import SearchField from '../SearchField.svelte';
	import { findUnavailableReason, insertLibraryItem } from './insertions.ts';
	import { filterLibrary, LIBRARY, type LibraryItem } from './library.ts';

	const COLUMNS = 2;
	const ITEM_SELECTOR = '[data-library-item]';

	const session = getStudioSession();
	const idPrefix = $props.id();

	let query = $state('');
	let activeId = $state<string | undefined>();
	let announcement = $state('');
	let grid: HTMLElement | undefined = $state();

	const groups = $derived(filterLibrary(LIBRARY, query));
	const items = $derived(groups.flatMap((group) => group.items));
	const focusId = $derived(items.some((item) => item.id === activeId) ? activeId : items[0]?.id);

	const STEPS: Readonly<Record<string, number>> = {
		ArrowLeft: -1,
		ArrowRight: 1,
		ArrowUp: -COLUMNS,
		ArrowDown: COLUMNS
	};

	function insert(item: LibraryItem) {
		activeId = item.id;
		if (findUnavailableReason(session, item)) return;
		insertLibraryItem(session, item);
		announcement = `${item.label} inserted`;
	}

	function focusItemAt(index: number) {
		const elements = grid?.querySelectorAll<HTMLElement>(ITEM_SELECTOR);
		const target = elements?.[index];
		if (!target) return;
		activeId = items[index]?.id;
		target.focus();
	}

	function handleGridKeydown(event: KeyboardEvent) {
		const index = items.findIndex((item) => item.id === focusId);
		const last = items.length - 1;
		let next: number | undefined;
		if (event.key in STEPS) next = Math.min(Math.max(index + STEPS[event.key], 0), last);
		else if (event.key === 'Home') next = 0;
		else if (event.key === 'End') next = last;
		if (next === undefined) return;
		event.preventDefault();
		focusItemAt(next);
	}

	function handleSearchKeydown(event: KeyboardEvent) {
		if (event.key !== 'ArrowDown' || items.length === 0) return;
		event.preventDefault();
		focusItemAt(0);
	}
</script>

<div class="insert-panel">
	<div class="toolbar">
		<SearchField
			label="Search blocks"
			placeholder="Search blocks"
			bind:value={query}
			onkeydown={handleSearchKeydown}
		/>
	</div>
	<div class="scroller" bind:this={grid} style:--library-columns={COLUMNS}>
		{#if groups.length === 0}
			<p class="empty">No blocks match “{query.trim()}”.</p>
		{/if}
		{#each groups as group (group.label)}
			<section class="group" aria-labelledby="{idPrefix}-{group.label}">
				<h3 class="group-title" id="{idPrefix}-{group.label}">{group.label}</h3>
				<ul class="items">
					{#each group.items as item (item.id)}
						{@const reason = findUnavailableReason(session, item)}
						<li>
							<button
								type="button"
								class="item"
								aria-disabled={reason ? true : undefined}
								tabindex={item.id === focusId ? 0 : -1}
								data-library-item
								{@attach tooltip(
									{ label: item.label, detail: reason ?? item.description },
									'right'
								)}
								onclick={() => insert(item)}
								onkeydown={handleGridKeydown}
								onfocus={() => (activeId = item.id)}
							>
								<item.icon class="studio-icon" aria-hidden="true" />
								<span class="label">{item.label}</span>
							</button>
						</li>
					{/each}
				</ul>
			</section>
		{/each}
	</div>
	<p class="visually-hidden" aria-live="polite">{announcement}</p>
</div>

<style>
	.insert-panel {
		display: grid;
		grid-template-rows: auto minmax(0, 1fr);
		block-size: 100%;
	}

	.toolbar {
		padding: var(--studio-gap-4) var(--studio-gap-4) var(--studio-gap-3);
	}

	.scroller {
		overflow-y: auto;
		padding-block-end: var(--studio-gap-5);
	}

	.group {
		padding-inline: var(--studio-gap-4);
	}

	.group + .group {
		margin-block-start: var(--studio-gap-3);
	}

	.group-title {
		padding: var(--studio-gap-4) var(--studio-gap-3) var(--studio-gap-2);
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		font-weight: var(--font-weight-semibold);
		line-height: var(--studio-line-height);
	}

	.items {
		display: grid;
		grid-template-columns: repeat(var(--library-columns), minmax(0, 1fr));
		gap: var(--studio-gap-1);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.item {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-4);
		inline-size: 100%;
		block-size: var(--studio-tree-row-height);
		padding-inline: var(--studio-gap-3);
		border-radius: var(--studio-radius);
		color: var(--studio-text);
		text-align: start;
		transition: background-color var(--studio-duration) linear;
	}

	.item :global(.studio-icon) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
		color: var(--studio-text-muted);
	}

	.item:hover:not([aria-disabled]) {
		background-color: var(--studio-hover);
	}

	.item:hover:not([aria-disabled]) :global(.studio-icon) {
		color: var(--studio-text);
	}

	.item:active:not([aria-disabled]) {
		background-color: var(--studio-pressed);
	}

	.item[aria-disabled],
	.item[aria-disabled] :global(.studio-icon) {
		color: var(--studio-text-disabled);
	}

	.label {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.empty {
		padding: var(--studio-gap-5) var(--studio-gap-5);
		color: var(--studio-text-subtle);
	}
</style>
