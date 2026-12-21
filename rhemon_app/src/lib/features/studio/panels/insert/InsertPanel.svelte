<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { getStudioSession } from '../../session/studio-session.svelte.ts';
	import SearchField from '../SearchField.svelte';
	import { findNextItem } from './grid-navigation.ts';
	import { findUnavailableReason, insertLibraryItem } from './insertions.ts';
	import { filterLibrary, isPlanned, LIBRARY, type LibraryItem } from './library.ts';
	import LibraryItemButton from './LibraryItemButton.svelte';

	const ITEM_SELECTOR = '[data-library-item]';

	const session = getStudioSession();
	const idPrefix = $props.id();

	let query = $state('');
	let activeId = $state<string | undefined>();
	let announcement = $state('');
	let library: HTMLElement | undefined = $state();

	const groups = $derived(filterLibrary(LIBRARY, query));
	const items = $derived(groups.flatMap((group) => group.items));
	const focusId = $derived(items.some((item) => item.id === activeId) ? activeId : items[0]?.id);

	function insert(item: LibraryItem) {
		activeId = item.id;
		if (findUnavailableReason(session, item)) return;
		insertLibraryItem(session, item);
		announcement = item.action.kind === 'connector' ? '' : `${item.label} inserted`;
	}

	function listItemElements(): HTMLElement[] {
		return [...(library?.querySelectorAll<HTMLElement>(ITEM_SELECTOR) ?? [])];
	}

	function focusItemAt(index: number) {
		const target = listItemElements()[index];
		if (!target) return;
		activeId = items[index]?.id;
		target.focus();
	}

	function handleItemKeydown(event: KeyboardEvent) {
		const index = items.findIndex((item) => item.id === focusId);
		const boxes = listItemElements().map((element) => element.getBoundingClientRect());
		const next = findNextItem(boxes, index, event.key);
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
			label={m.studio_insert_search()}
			placeholder={m.studio_insert_search()}
			bind:value={query}
			onkeydown={handleSearchKeydown}
		/>
	</div>
	<div class="scroller" bind:this={library}>
		{#if groups.length === 0}
			<p class="empty">{m.studio_insert_no_match({ query: query.trim() })}</p>
		{/if}
		{#each groups as group (group.label)}
			{@const titleId = `${idPrefix}-${group.label}`}
			<section class="group" aria-labelledby={titleId}>
				<header class="group-header">
					<h3 class="group-title" id={titleId}>{group.label}</h3>
					{#if group.items.every(isPlanned)}
						<span class="group-status">{m.studio_planned_title()}</span>
					{/if}
				</header>
				<ul class={['items', group.display]}>
					{#each group.items as item (item.id)}
						<li>
							<LibraryItemButton
								{item}
								display={group.display}
								reason={findUnavailableReason(session, item)}
								focusable={item.id === focusId}
								onclick={() => insert(item)}
								onkeydown={handleItemKeydown}
								onfocus={() => (activeId = item.id)}
							/>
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
		margin-block-start: var(--studio-gap-2);
	}

	.group-header {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: var(--studio-gap-4);
		padding: var(--studio-gap-4) var(--studio-gap-3) var(--studio-gap-2);
	}

	.group-title {
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
		font-weight: var(--font-weight-semibold);
		line-height: var(--studio-line-height);
	}

	.group-status {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-xs);
	}

	.items {
		--library-columns: 3;
		--library-column-share: calc(
			(100% - (var(--library-columns) - 1) * var(--studio-gap-1)) / var(--library-columns)
		);

		display: grid;
		grid-template-columns: repeat(
			auto-fill,
			minmax(max(var(--library-item-min), var(--library-column-share)), 1fr)
		);
		gap: var(--studio-gap-1);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.compact {
		--library-item-min: 5.5rem;
	}

	.preview {
		--library-item-min: 4.5rem;
	}

	.empty {
		padding: var(--studio-gap-5) var(--studio-gap-5);
		color: var(--studio-text-subtle);
	}
</style>
