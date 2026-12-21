<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { untrack } from 'svelte';
	import { boundingRect } from '../canvas/geometry.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import type { TableEditor } from './table-editor.svelte.ts';
	import { findCellElement, findTableRegion } from './table-geometry.ts';
	import TableSurface from './TableSurface.svelte';
	import TableToolbar from './TableToolbar.svelte';

	interface Props {
		table: TableEditor;
		container: HTMLElement;
	}

	const BAR_MARGIN = 8;
	const BAR_OFFSET = 24;
	const BAR_HEIGHT = 34;
	const BAR_WIDTH = 480;

	let { table, container }: Props = $props();

	const session = getStudioSession();
	const { editor, interaction } = session;

	let surface = $state<{ returnFocus: () => void }>();

	const box = $derived(editor.boxes.get(table.id));
	const position = $derived.by(() => {
		if (!box) return undefined;
		const bounds = boundingRect(box);
		const start = editor.toScreen({ x: bounds.x, y: bounds.y });
		const end = editor.toScreen({ x: bounds.x, y: bounds.y + bounds.height });
		const above = start.y - BAR_HEIGHT - BAR_OFFSET;
		const below = Math.min(end.y + BAR_OFFSET, editor.viewport.height - BAR_HEIGHT - BAR_MARGIN);
		const widest = Math.max(editor.viewport.width - BAR_WIDTH, BAR_MARGIN);
		return {
			x: Math.round(Math.min(Math.max(start.x, BAR_MARGIN), widest)),
			y: Math.round(above >= BAR_MARGIN ? above : below)
		};
	});
	const revision = $derived([editor.viewport.x, editor.viewport.y, editor.viewport.zoom, box]);
	const stillEditing = $derived(
		table.node !== undefined &&
			!editor.readerPreview &&
			editor.selection.ids.length === 1 &&
			editor.selection.has(table.id)
	);

	$effect(() => {
		if (!stillEditing) untrack(() => session.finishTableEdit());
	});

	$effect(() => {
		const { focusCell } = table;
		if (focusCell) untrack(() => revealCell(focusCell.cell.id));
	});

	function revealCell(cellId: string) {
		const region = findTableRegion(container, table.id);
		const cell = region && findCellElement(region, cellId);
		if (!cell) return;
		const view = container.getBoundingClientRect();
		const target = cell.getBoundingClientRect();
		const shift = (start: number, end: number, from: number, to: number) => {
			if (start >= from + BAR_MARGIN && end <= to - BAR_MARGIN) return 0;
			if (end - start > to - from - 2 * BAR_MARGIN) return 0;
			return start < from + BAR_MARGIN ? from + BAR_MARGIN - start : to - BAR_MARGIN - end;
		};
		const x = shift(target.left, target.right, view.left, view.right);
		const y = shift(target.top, target.bottom, view.top, view.bottom);
		if (x !== 0 || y !== 0) editor.viewport.panBy(x, y);
	}

	function leave() {
		session.finishTableEdit();
		session.focusCanvas();
	}
</script>

<TableSurface
	bind:this={surface}
	{table}
	{container}
	{revision}
	isPanning={() => interaction.spacePressed || interaction.panTool}
	isTextHeld={() => session.sources.holdsTextEdit}
	onleave={leave}
/>
{#if position}
	<div class="toolbar-position" style:left="{position.x}px" style:top="{position.y}px">
		<TableToolbar {table} apple={session.apple} returnFocus={() => surface?.returnFocus()} />
	</div>
{/if}

<style>
	.toolbar-position {
		position: absolute;
		z-index: var(--studio-layer-chrome);
	}
</style>
