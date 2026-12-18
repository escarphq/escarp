<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { NodeId } from '#lib/features/documents/types.ts';
	import { focusItem, moveFocusIndex } from './roving-focus.ts';
	import StudioPanel from './StudioPanel.svelte';
	import type { OutlineEntry, SelectionMode } from './types.ts';

	interface Props {
		entries: readonly OutlineEntry[];
		selectedIds: readonly NodeId[];
		onselect: (id: NodeId, mode: SelectionMode) => void;
	}

	let { entries, selectedIds, onselect }: Props = $props();

	let tree: HTMLUListElement | undefined = $state();
	let activeIndex = $state(0);

	const focusIndex = $derived(Math.min(activeIndex, Math.max(entries.length - 1, 0)));

	function selectEntry(index: number, mode: SelectionMode) {
		const entry = entries[index];
		activeIndex = index;
		if (entry && !entry.locked) onselect(entry.id, mode);
	}

	function handleKeydown(event: KeyboardEvent) {
		if (event.key === ' ' || event.key === 'Enter') {
			event.preventDefault();
			event.stopPropagation();
			selectEntry(focusIndex, event.ctrlKey || event.metaKey ? 'toggle' : 'replace');
			return;
		}
		const next = moveFocusIndex(event.key, focusIndex, entries.length);
		if (next === undefined) return;
		event.preventDefault();
		event.stopPropagation();
		activeIndex = next;
		focusItem(tree, next);
	}
</script>

<StudioPanel title="Reading order">
	<ul
		bind:this={tree}
		class="outline"
		role="tree"
		aria-label="Reading order"
		aria-multiselectable="true"
		tabindex="-1"
	>
		{#each entries as entry, index (entry.id)}
			{@const selected = selectedIds.includes(entry.id)}
			<li
				class={['entry', { selected, structural: entry.locked }]}
				role="treeitem"
				aria-level={entry.depth + 1}
				aria-selected={entry.locked ? undefined : selected}
				aria-expanded={entry.hasChildren || undefined}
				tabindex={index === focusIndex ? 0 : -1}
				style:--outline-depth={entry.depth}
				data-roving-item
				onclick={(event) =>
					selectEntry(
						index,
						event.shiftKey || event.ctrlKey || event.metaKey ? 'toggle' : 'replace'
					)}
				onkeydown={handleKeydown}
				onfocus={() => (activeIndex = index)}
			>
				<entry.icon class="icon" aria-hidden="true" />
				<span class="label">{entry.label}</span>
				<span class="visually-hidden">, {entry.typeLabel}</span>
			</li>
		{/each}
	</ul>
</StudioPanel>

<style>
	.outline {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.entry {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		min-block-size: var(--size-control-sm);
		padding-inline: calc(var(--space-4) + var(--outline-depth) * var(--space-4)) var(--space-3);
		font-size: var(--font-size-sm);
		cursor: default;
	}

	.entry:hover {
		background-color: var(--color-surface-muted);
	}

	.entry:focus-visible {
		outline-offset: calc(-1 * var(--border-width-thick));
	}

	.selected,
	.selected:hover {
		background-color: color-mix(in oklch, var(--color-accent) 16%, transparent);
	}

	.structural {
		color: var(--color-text-muted);
		font-weight: var(--font-weight-medium);
	}

	.label {
		flex: 1;
		min-inline-size: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.entry :global(.icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		color: var(--color-text-muted);
	}
</style>
