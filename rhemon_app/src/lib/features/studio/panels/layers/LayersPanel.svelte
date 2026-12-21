<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { tick, untrack } from 'svelte';
	import type { NodeId } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../../session/studio-session.svelte.ts';
	import {
		listAncestors,
		listLayerRows,
		listSelectionDescendants,
		reuseLayerRows
	} from '../entries.ts';
	import { moveFocusIndex } from '../roving-focus.ts';
	import SearchField from '../SearchField.svelte';
	import type { LayerRow, SelectionMode } from '../types.ts';
	import LayerTreeRow from './LayerTreeRow.svelte';
	import { getLayerTreeState } from './layer-tree-state.svelte.ts';

	const session = getStudioSession();
	const { editor } = session;
	const layerTree = getLayerTreeState(session);

	let tree: HTMLUListElement | undefined = $state();
	let focusedId = $state<NodeId | undefined>();

	let previousRows: readonly LayerRow[] = [];
	const rows = $derived.by(() => {
		const next = listLayerRows(editor.document, editor.tree, 'canvas', {
			collapsed: layerTree.collapsed,
			query: layerTree.query
		});
		previousRows = reuseLayerRows(previousRows, next);
		return previousRows;
	});
	const focusIndex = $derived(findFocusIndex(rows, focusedId));
	const selectedIds = $derived(new Set(editor.selectedIds));
	const primaryId = $derived(editor.selectedIds.at(-1));
	const selectionDescendants = $derived(listSelectionDescendants(rows, selectedIds));

	$effect(() => {
		const ids = editor.selection.ids;
		untrack(() => void revealSelection(ids));
	});

	function findFocusIndex(list: readonly LayerRow[], id: NodeId | undefined): number {
		const focused = list.findIndex((row) => row.id === id);
		if (focused !== -1) return focused;
		const selected = list.findIndex((row) => editor.selection.has(row.id));
		return Math.max(selected, 0);
	}

	function isSelectable(row: LayerRow): boolean {
		return editor.can(row.id, 'select');
	}

	async function revealSelection(ids: readonly NodeId[]) {
		if (ids.length === 0) return;
		for (const id of ids) {
			for (const ancestorId of listAncestors(editor.tree, id))
				layerTree.collapsed.delete(ancestorId);
		}
		await tick();
		findRowElement(ids.at(-1))?.scrollIntoView({ block: 'nearest' });
	}

	function findRowElement(id: NodeId | undefined): HTMLElement | undefined {
		if (id === undefined) return undefined;
		return tree?.querySelector<HTMLElement>(`[data-layer-id="${CSS.escape(id)}"]`) ?? undefined;
	}

	async function focusRow(id: NodeId) {
		focusedId = id;
		await tick();
		findRowElement(id)?.focus();
	}

	function selectRange(row: LayerRow) {
		const anchorIndex = rows.findIndex((candidate) => candidate.id === layerTree.anchorId);
		const targetIndex = rows.indexOf(row);
		if (anchorIndex === -1) {
			editor.selection.replace([row.id]);
			layerTree.anchorId = row.id;
			return;
		}
		const [start, end] = [anchorIndex, targetIndex].sort((a, b) => a - b);
		editor.selection.replace(
			rows
				.slice(start, end + 1)
				.filter(isSelectable)
				.map((candidate) => candidate.id)
		);
	}

	function selectRow(row: LayerRow, mode: SelectionMode) {
		if (!isSelectable(row)) {
			if (mode === 'replace') editor.selection.clear();
			return;
		}
		if (mode === 'range') {
			selectRange(row);
			return;
		}
		if (mode === 'toggle') editor.selection.toggle(row.id);
		else editor.selection.replace([row.id]);
		layerTree.anchorId = row.id;
	}

	function readSelectionMode(event: MouseEvent | KeyboardEvent): SelectionMode {
		if (event.shiftKey) return 'range';
		return event.ctrlKey || event.metaKey ? 'toggle' : 'replace';
	}

	function toggleRow(row: LayerRow) {
		if (!row.hasChildren || layerTree.query.trim() !== '') return;
		if (row.expanded) layerTree.collapsed.add(row.id);
		else layerTree.collapsed.delete(row.id);
	}

	function handleRowClick(event: MouseEvent, row: LayerRow) {
		const target = event.target as Element;
		focusedId = row.id;
		if (target.closest('[data-layer-action]')) return;
		if (target.closest('[data-layer-toggle]')) {
			toggleRow(row);
			return;
		}
		selectRow(row, readSelectionMode(event));
	}

	function handleHorizontalKey(key: string, row: LayerRow) {
		if (key === 'ArrowRight') {
			if (row.hasChildren && !row.expanded) toggleRow(row);
			else if (row.expanded) void focusRow(rows[rows.indexOf(row) + 1].id);
			return;
		}
		if (row.expanded && layerTree.query.trim() === '') toggleRow(row);
		else if (row.parentId !== undefined) void focusRow(row.parentId);
	}

	function handleRowKeydown(event: KeyboardEvent, row: LayerRow) {
		if (event.target !== event.currentTarget) return;
		if (event.key === 'Enter' || event.key === ' ') {
			event.preventDefault();
			selectRow(row, readSelectionMode(event));
			return;
		}
		if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
			event.preventDefault();
			handleHorizontalKey(event.key, row);
			return;
		}
		const next = moveFocusIndex(event.key, rows.indexOf(row), rows.length);
		if (next === undefined) return;
		event.preventDefault();
		void focusRow(rows[next].id);
		if (event.shiftKey) selectRange(rows[next]);
	}

	function handleSearchKeydown(event: KeyboardEvent) {
		if (event.key !== 'ArrowDown' || rows.length === 0) return;
		event.preventDefault();
		void focusRow(rows[focusIndex].id);
	}

	function hoverRow(row: LayerRow) {
		editor.hoveredId = isSelectable(row) ? row.id : undefined;
	}

	function leaveRow(row: LayerRow) {
		if (editor.hoveredId === row.id) editor.hoveredId = undefined;
	}
</script>

<div class="layers-panel">
	<div class="toolbar">
		<SearchField
			label={m.studio_layers_filter()}
			placeholder={m.studio_layers_filter()}
			bind:value={layerTree.query}
			onkeydown={handleSearchKeydown}
		/>
	</div>
	<div class="scroller">
		{#if rows.length === 0}
			<p class="empty">
				{layerTree.query.trim() === '' ? m.studio_layers_none() : m.studio_layers_no_match()}
			</p>
		{:else}
			<ul
				bind:this={tree}
				class="tree"
				role="tree"
				aria-label={m.studio_left_tab_layers()}
				aria-multiselectable="true"
			>
				{#each rows as row, index (row.id)}
					<LayerTreeRow
						{row}
						selected={selectedIds.has(row.id)}
						primary={row.id === primaryId}
						withinSelection={selectionDescendants.has(row.id)}
						selectable={isSelectable(row)}
						hovered={editor.hoveredId === row.id}
						focusable={index === focusIndex}
						onclick={(event: MouseEvent) => handleRowClick(event, row)}
						onkeydown={(event: KeyboardEvent) => handleRowKeydown(event, row)}
						onfocus={() => (focusedId = row.id)}
						onpointerenter={() => hoverRow(row)}
						onpointerleave={() => leaveRow(row)}
					/>
				{/each}
			</ul>
		{/if}
	</div>
</div>

<style>
	.layers-panel {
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

	.tree {
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.empty {
		padding: var(--studio-gap-5);
		color: var(--studio-text-subtle);
	}
</style>
