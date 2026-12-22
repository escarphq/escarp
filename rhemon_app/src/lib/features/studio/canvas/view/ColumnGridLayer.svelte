<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { CanvasEditor } from '../canvas-editor.svelte.ts';

	interface Props {
		editor: CanvasEditor;
	}

	let { editor }: Props = $props();

	const bands = $derived.by(() => {
		const area = editor.canvasArea;
		if (!editor.columnGridVisible || !area) return [];
		const top = editor.toScreen({ x: 0, y: area.y }).y;
		const bottom = editor.toScreen({ x: 0, y: area.y + area.height }).y;
		return editor.columns.map(({ start, end }) => {
			const left = editor.toScreen({ x: area.x + start, y: 0 }).x;
			const right = editor.toScreen({ x: area.x + end, y: 0 }).x;
			return { left, top, width: right - left, height: bottom - top };
		});
	});
</script>

{#if bands.length > 0}
	<div class="columns" aria-hidden="true">
		{#each bands as band, index (index)}
			<div
				class="column"
				style:inset-inline-start="{band.left}px"
				style:inset-block-start="{band.top}px"
				style:inline-size="{band.width}px"
				style:block-size="{band.height}px"
			></div>
		{/each}
	</div>
{/if}

<style>
	.columns {
		position: absolute;
		inset: 0;
		z-index: var(--studio-layer-overlay);
		overflow: hidden;
		pointer-events: none;
	}

	.column {
		position: absolute;
		background-color: var(--studio-column-grid);
	}
</style>
