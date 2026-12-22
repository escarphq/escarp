<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { tick, untrack } from 'svelte';
	import type { NodeId } from '#lib/features/documents/types.ts';
	import { renameLayer, toggleLayerLocks } from '../../canvas/layer-edits.ts';
	import type { ReadingTarget } from '../../canvas/layer-moves.ts';
	import type { LayerView } from '../../session/studio-preferences.ts';
	import { getStudioSession } from '../../session/studio-session.svelte.ts';
	import Segmented from '../../ui/Segmented.svelte';
	import {
		listAncestors,
		listLayerRows,
		listSelectionDescendants,
		readLayerName,
		reuseLayerRows
	} from '../entries.ts';
	import { moveFocusIndex } from '../roving-focus.ts';
	import SearchField from '../SearchField.svelte';
	import type { DropZone, LayerRow, SelectionMode } from '../types.ts';
	import LayerTreeRow from './LayerTreeRow.svelte';
	import {
		describeReadingMoveBlocker,
		describeRestackBlocker,
		moveLayersInReadingOrder,
		restackLayersInTree,
		shiftLayersByKey,
		type LayerShiftKey
	} from './layer-actions.ts';
	import { getLayerTreeState } from './layer-tree-state.svelte.ts';

	interface Dragging {
		ids: readonly NodeId[];
	}

	interface DropTarget {
		id: NodeId;
		zone: DropZone;
		blocker: string | undefined;
	}

	const session = getStudioSession();
	const { editor } = session;
	const layerTree = getLayerTreeState(session);

	const VIEW_OPTIONS: readonly { value: LayerView; label: string }[] = [
		{ value: 'reading', label: m.studio_layers_view_reading() },
		{ value: 'stacking', label: m.studio_layers_view_stacking() }
	];
	const CONTAINER_TYPES: ReadonlySet<string> = new Set(['article', 'profile', 'section', 'group']);
	const EDGE_SHARE = 0.25;
	const HALF = 0.5;
	const SHIFT_KEYS: Readonly<Record<string, LayerShiftKey>> = {
		ArrowUp: 'up',
		ArrowDown: 'down',
		ArrowLeft: 'outdent',
		ArrowRight: 'indent'
	};

	let tree: HTMLUListElement | undefined = $state();
	let focusedId = $state<NodeId | undefined>();
	let dragging = $state.raw<Dragging | undefined>();
	let dropTarget = $state.raw<DropTarget | undefined>();

	let previousRows: readonly LayerRow[] = [];
	const rows = $derived.by(() => {
		const next = listLayerRows(editor.document, editor.tree, 'canvas', {
			collapsed: layerTree.collapsed,
			query: layerTree.query,
			breakpoint: editor.breakpoint,
			view: layerTree.view
		});
		previousRows = reuseLayerRows(previousRows, next);
		return previousRows;
	});
	const focusIndex = $derived(findFocusIndex(rows, focusedId));
	const selectedIds = $derived(new Set(editor.selectedIds));
	const primaryId = $derived(editor.selectedIds.at(-1));
	const selectionDescendants = $derived(listSelectionDescendants(rows, selectedIds));
	const dropHint = $derived(
		dropTarget?.blocker ??
			(layerTree.view === 'reading'
				? m.studio_layers_drop_reading()
				: m.studio_layers_drop_stacking())
	);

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

	function listTargets(row: LayerRow): readonly NodeId[] {
		return editor.selection.has(row.id) ? editor.selection.ids : [row.id];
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

	function handleRowDoubleClick(event: MouseEvent, row: LayerRow) {
		const target = event.target as Element;
		if (target.closest('[data-layer-action], [data-layer-toggle]')) return;
		startRename(row);
	}

	function startRename(row: LayerRow) {
		if (row.lockable) layerTree.renamingId = row.id;
	}

	function finishRename(row: LayerRow, value: string) {
		layerTree.renamingId = undefined;
		const unnamed = readLayerName(editor.document, row.id) === undefined;
		if (!(unnamed && value.trim() === row.label)) renameLayer(editor, row.id, value);
		void focusRow(row.id);
	}

	function cancelRename(row: LayerRow) {
		layerTree.renamingId = undefined;
		void focusRow(row.id);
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

	function isLockShortcut(event: KeyboardEvent): boolean {
		const mod = session.apple ? event.metaKey : event.ctrlKey;
		return mod && event.shiftKey && !event.altKey && event.code === 'KeyL';
	}

	function shiftRow(row: LayerRow, key: LayerShiftKey) {
		const ids = listTargets(row);
		if (layerTree.view === 'stacking' && !editor.selection.has(row.id) && isSelectable(row)) {
			editor.selection.replace([row.id]);
		}
		if (shiftLayersByKey(session, ids, key)) void focusRow(row.id);
	}

	function handleLayerKey(event: KeyboardEvent, row: LayerRow): boolean {
		const plain = !event.altKey && !event.shiftKey && !event.ctrlKey && !event.metaKey;
		if (event.key === 'F2' && plain) {
			startRename(row);
			return true;
		}
		if (isLockShortcut(event)) {
			toggleLayerLocks(editor, listTargets(row));
			return true;
		}
		const shift = SHIFT_KEYS[event.key];
		if (shift && event.altKey && event.shiftKey && !event.ctrlKey && !event.metaKey) {
			shiftRow(row, shift);
			return true;
		}
		return false;
	}

	function handleRowKeydown(event: KeyboardEvent, row: LayerRow) {
		if (event.target !== event.currentTarget) return;
		if (handleLayerKey(event, row)) {
			event.preventDefault();
			return;
		}
		if (event.altKey) return;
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

	function isDraggable(row: LayerRow): boolean {
		if (row.parentId === undefined || layerTree.renamingId !== undefined) return false;
		return layerTree.view === 'reading' || (row.stack !== undefined && row.stackEditable);
	}

	function readZone(event: DragEvent, row: LayerRow): DropZone {
		const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
		const ratio = (event.clientY - rect.top) / rect.height;
		if (layerTree.view === 'reading') {
			const type = editor.document.nodes[row.id]?.type ?? '';
			if (row.parentId === undefined) return 'into';
			if (CONTAINER_TYPES.has(type) && ratio >= EDGE_SHARE && ratio <= 1 - EDGE_SHARE) {
				return 'into';
			}
		}
		return ratio < HALF ? 'before' : 'after';
	}

	function readReadingTarget(row: LayerRow, zone: DropZone): ReadingTarget {
		if (zone === 'into' || row.parentId === undefined) {
			return { parentId: row.id, index: (editor.tree.children.get(row.id) ?? []).length };
		}
		const index = (editor.tree.children.get(row.parentId) ?? []).indexOf(row.id);
		return { parentId: row.parentId, index: zone === 'before' ? index : index + 1 };
	}

	function describeDropBlocker(ids: readonly NodeId[], row: LayerRow, zone: DropZone) {
		if (layerTree.view === 'reading') {
			return describeReadingMoveBlocker(session, ids, readReadingTarget(row, zone));
		}
		if (ids.includes(row.id)) return undefined;
		return describeRestackBlocker(session, ids, row.id);
	}

	function handleDragStart(event: DragEvent, row: LayerRow) {
		dragging = { ids: listTargets(row) };
		event.dataTransfer?.setData('text/plain', row.label);
		if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move';
	}

	function handleDragOver(event: DragEvent, row: LayerRow) {
		if (!dragging) return;
		const zone = readZone(event, row);
		if (dropTarget?.id !== row.id || dropTarget.zone !== zone) {
			dropTarget = { id: row.id, zone, blocker: describeDropBlocker(dragging.ids, row, zone) };
		}
		if (dropTarget.blocker !== undefined) return;
		event.preventDefault();
		if (event.dataTransfer) event.dataTransfer.dropEffect = 'move';
	}

	function handleDragLeave(event: DragEvent, row: LayerRow) {
		const next = event.relatedTarget;
		if (next instanceof Node && (event.currentTarget as Node).contains(next)) return;
		if (dropTarget?.id === row.id) dropTarget = undefined;
	}

	function handleDrop(event: DragEvent, row: LayerRow) {
		event.preventDefault();
		const ids = dragging?.ids ?? [];
		const zone = readZone(event, row);
		endDrag();
		if (ids.length === 0 || ids.includes(row.id)) return;
		if (layerTree.view === 'reading') {
			moveLayersInReadingOrder(session, ids, readReadingTarget(row, zone));
		} else {
			restackLayersInTree(session, ids, row.id, zone === 'before' ? 'above' : 'below');
		}
	}

	function endDrag() {
		dragging = undefined;
		dropTarget = undefined;
	}
</script>

<div class="layers-panel">
	<div class="toolbar">
		<Segmented
			label={m.studio_layers_view_label()}
			options={VIEW_OPTIONS}
			value={layerTree.view}
			onchange={(view: LayerView) => layerTree.setView(view)}
		/>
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
				data-layer-view={layerTree.view}
			>
				{#each rows as row, index (row.id)}
					<LayerTreeRow
						{row}
						view={layerTree.view}
						selected={selectedIds.has(row.id)}
						primary={row.id === primaryId}
						withinSelection={selectionDescendants.has(row.id)}
						selectable={isSelectable(row)}
						hovered={editor.hoveredId === row.id}
						focusable={index === focusIndex}
						renaming={layerTree.renamingId === row.id}
						drop={dropTarget?.id === row.id && dropTarget.blocker === undefined
							? dropTarget.zone
							: undefined}
						drag={{
							draggable: isDraggable(row),
							ondragstart: (event: DragEvent) => handleDragStart(event, row),
							ondragover: (event: DragEvent) => handleDragOver(event, row),
							ondragleave: (event: DragEvent) => handleDragLeave(event, row),
							ondrop: (event: DragEvent) => handleDrop(event, row),
							ondragend: endDrag
						}}
						onclick={(event: MouseEvent) => handleRowClick(event, row)}
						ondblclick={(event: MouseEvent) => handleRowDoubleClick(event, row)}
						onkeydown={(event: KeyboardEvent) => handleRowKeydown(event, row)}
						onfocus={() => (focusedId = row.id)}
						onpointerenter={() => hoverRow(row)}
						onpointerleave={() => leaveRow(row)}
						ontogglelock={() => toggleLayerLocks(editor, [row.id])}
						onrename={(value: string) => finishRename(row, value)}
						oncancelrename={() => cancelRename(row)}
					/>
				{/each}
			</ul>
		{/if}
	</div>
	{#if dragging}
		<p class={['drop-hint', { blocked: dropTarget?.blocker !== undefined }]} aria-hidden="true">
			{dropHint}
		</p>
	{/if}
</div>

<style>
	.layers-panel {
		display: grid;
		grid-template-rows: auto minmax(0, 1fr) auto;
		block-size: 100%;
	}

	.toolbar {
		display: grid;
		gap: var(--studio-gap-3);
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

	.drop-hint {
		margin: 0;
		padding: var(--studio-gap-3) var(--studio-gap-4);
		border-block-start: 1px solid var(--studio-border);
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
	}

	.drop-hint.blocked {
		color: var(--studio-text);
	}
</style>
