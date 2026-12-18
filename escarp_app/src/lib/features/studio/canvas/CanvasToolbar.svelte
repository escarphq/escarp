<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import {
		Circle,
		Eye,
		Grid3x3,
		Maximize,
		Redo2,
		Square,
		Trash,
		Undo2,
		ZoomIn,
		ZoomOut
	} from '@lucide/svelte';
	import type { CommandRegistry } from '../core/commands.ts';
	import BreakpointSwitcher from './BreakpointSwitcher.svelte';
	import type { CanvasEditor } from './canvas-editor.svelte.ts';
	import ToolbarButton from './ToolbarButton.svelte';

	interface Props {
		editor: CanvasEditor;
		commands: CommandRegistry;
	}

	let { editor, commands }: Props = $props();

	const zoomPercentage = $derived(Math.round(editor.viewport.zoom * 100));
</script>

<div class="toolbar" role="toolbar" aria-label="Canvas tools">
	<div class="group">
		<ToolbarButton {commands} id="undo" icon={Undo2} />
		<ToolbarButton {commands} id="redo" icon={Redo2} />
	</div>
	<div class="group">
		<ToolbarButton {commands} id="insert-rectangle" icon={Square} />
		<ToolbarButton {commands} id="insert-ellipse" icon={Circle} />
		<ToolbarButton {commands} id="delete" icon={Trash} />
	</div>
	<div class="group">
		<ToolbarButton {commands} id="zoom-out" icon={ZoomOut} />
		<button
			type="button"
			class="zoom-level"
			title="Reset zoom to 100 %"
			onclick={() => editor.viewport.zoomAt(editor.viewport.center(), 1)}
		>
			<span class="visually-hidden">Zoom level</span>
			{zoomPercentage}%
		</button>
		<ToolbarButton {commands} id="zoom-in" icon={ZoomIn} />
		<ToolbarButton {commands} id="zoom-to-fit" icon={Maximize} />
	</div>
	<div class="group">
		<ToolbarButton {commands} id="toggle-grid" icon={Grid3x3} pressed={editor.gridSnapping} />
		<ToolbarButton
			{commands}
			id="toggle-reader-preview"
			icon={Eye}
			pressed={editor.readerPreview}
		/>
	</div>
	<div class="breakpoints">
		<BreakpointSwitcher {editor} />
	</div>
</div>

<style>
	.toolbar {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-3);
		padding: var(--space-2) var(--space-4);
		border-block-end: var(--border-width-thin) solid var(--color-border);
		background-color: var(--color-surface);
	}

	.group {
		display: flex;
		align-items: center;
		gap: var(--space-1);
		padding-inline-end: var(--space-3);
		border-inline-end: var(--border-width-thin) solid var(--color-border);
	}

	.zoom-level {
		min-inline-size: var(--studio-zoom-label-size);
		padding: var(--space-1);
		border: none;
		border-radius: var(--radius-sm);
		background: none;
		color: var(--color-text);
		font-size: var(--font-size-sm);
		font-variant-numeric: tabular-nums;
		cursor: pointer;
	}

	.zoom-level:hover {
		background-color: var(--color-surface-muted);
	}

	.breakpoints {
		margin-inline-start: auto;
	}
</style>
