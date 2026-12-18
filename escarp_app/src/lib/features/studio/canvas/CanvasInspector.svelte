<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Frame } from '#lib/features/documents/types.ts';
	import { createElementEntry } from '../panels/entries.ts';
	import PropertiesPanel from '../panels/PropertiesPanel.svelte';
	import { updateFrame, updateShapeFill } from './actions.ts';
	import type { CanvasEditor } from './canvas-editor.svelte.ts';

	interface Props {
		editor: CanvasEditor;
	}

	let { editor }: Props = $props();

	const selectedId = $derived(editor.selectedIds.length === 1 ? editor.selectedIds[0] : undefined);
	const node = $derived(selectedId === undefined ? undefined : editor.document.nodes[selectedId]);
	const element = $derived(
		selectedId === undefined || !node ? undefined : createElementEntry(selectedId, node, 'canvas')
	);
	const frame = $derived(selectedId === undefined ? undefined : editor.frameOf(selectedId));
	const fill = $derived(
		node?.type === 'shape' && typeof node.fill === 'string' ? node.fill : undefined
	);
	const editable = $derived(
		selectedId !== undefined && editor.editable && editor.can(selectedId, 'move')
	);

	function changeFrame(next: Frame, label: string) {
		if (selectedId !== undefined) updateFrame(editor, selectedId, next, label);
	}

	function changeFill(next: string) {
		if (selectedId !== undefined) updateShapeFill(editor, selectedId, next);
	}
</script>

<div class="inspector">
	<PropertiesPanel
		{element}
		count={editor.selectedIds.length}
		{frame}
		{fill}
		{editable}
		onframechange={changeFrame}
		onfillchange={changeFill}
	/>
</div>

<style>
	.inspector {
		display: grid;
		min-block-size: 0;
		border-inline-start: var(--border-width-thin) solid var(--color-border);
		background-color: var(--color-surface);
	}
</style>
