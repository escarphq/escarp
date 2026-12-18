<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { NodeId } from '#lib/features/documents/types.ts';
	import { createElementEntry, listOutlineEntries } from '../panels/entries.ts';
	import LayersPanel from '../panels/LayersPanel.svelte';
	import OutlinePanel from '../panels/OutlinePanel.svelte';
	import type { SelectionMode } from '../panels/types.ts';
	import { placeSelectedLayers, shiftSelectedLayers } from './actions.ts';
	import type { CanvasEditor } from './canvas-editor.svelte.ts';
	import type { LayerPlacement, LayerShift } from './layers.ts';

	interface Props {
		editor: CanvasEditor;
	}

	let { editor }: Props = $props();

	const layers = $derived(
		editor.stackingOrder
			.toReversed()
			.map((id) => createElementEntry(id, editor.document.nodes[id], 'canvas'))
	);
	const outline = $derived(listOutlineEntries(editor.document, editor.tree, 'canvas'));
	const emptyMessage = $derived(
		editor.layout
			? 'This layout has no elements yet.'
			: 'Layers belong to free layouts. This breakpoint shows the reading order.'
	);

	function select(id: NodeId, mode: SelectionMode) {
		if (mode === 'toggle') editor.selection.toggle(id);
		else if (mode === 'add') editor.selection.add([id]);
		else editor.selection.replace([id]);
	}

	function shift(layerShift: LayerShift) {
		shiftSelectedLayers(editor, layerShift);
	}

	function place(anchorId: NodeId, placement: LayerPlacement) {
		placeSelectedLayers(editor, anchorId, placement);
	}
</script>

<div class="sidebar">
	<LayersPanel
		{layers}
		selectedIds={editor.selectedIds}
		editable={editor.editable}
		{emptyMessage}
		onselect={select}
		onshift={shift}
		onplace={place}
	/>
	<OutlinePanel entries={outline} selectedIds={editor.selectedIds} onselect={select} />
</div>

<style>
	.sidebar {
		display: grid;
		grid-template-rows: minmax(0, 1fr) minmax(0, 1fr);
		min-block-size: 0;
		border-inline-end: var(--border-width-thin) solid var(--color-border);
		background-color: var(--color-surface);
	}

	.sidebar > :global(:last-child) {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}
</style>
