<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { CanvasEditor } from './canvas-editor.svelte.ts';
	import type { CanvasInteraction } from './interaction.svelte.ts';
	import { boundingRect, unionRects } from './geometry.ts';
	import ScreenBox from './ScreenBox.svelte';
	import ScreenGuide from './ScreenGuide.svelte';
	import TransformHandles from './TransformHandles.svelte';

	interface Props {
		editor: CanvasEditor;
		interaction: CanvasInteraction;
	}

	let { editor, interaction }: Props = $props();

	const canvasBox = $derived(
		editor.layout
			? { x: 0, y: 0, width: editor.layout.width, height: editor.layout.height, rotation: 0 }
			: undefined
	);
	const hoveredBox = $derived(
		editor.hoveredId !== undefined && !editor.selectedIds.includes(editor.hoveredId)
			? editor.boxes.get(editor.hoveredId)
			: undefined
	);
	const selectedBoxes = $derived(
		editor.selectedIds.flatMap((id) => {
			const box = editor.boxes.get(id);
			return box ? [{ id, box }] : [];
		})
	);
	const groupBox = $derived.by(() => {
		if (selectedBoxes.length < 2) return undefined;
		const bounds = unionRects(selectedBoxes.map(({ box }) => boundingRect(box)));
		return bounds && { ...bounds, rotation: 0 };
	});
	const single = $derived(selectedBoxes.length === 1 ? selectedBoxes[0] : undefined);
</script>

<svg class="overlay" aria-hidden="true">
	{#if canvasBox}
		<ScreenBox {editor} box={canvasBox} class="canvas-bounds" />
	{/if}
	{#if hoveredBox}
		<ScreenBox {editor} box={hoveredBox} class="hover-outline" />
	{/if}
	{#if groupBox}
		<ScreenBox {editor} box={groupBox} class="group-outline" />
	{/if}
	{#each selectedBoxes as { id, box } (id)}
		<ScreenBox
			{editor}
			{box}
			class={editor.editable ? 'selection-outline' : 'selection-outline readonly'}
		/>
	{/each}
	{#if single && (editor.can(single.id, 'resize') || editor.can(single.id, 'rotate'))}
		<ScreenBox {editor} box={single.box} class="handle-frame">
			{#snippet children({ width, height })}
				<TransformHandles
					{width}
					{height}
					rotation={single.box.rotation}
					resizable={editor.can(single.id, 'resize')}
					rotatable={editor.can(single.id, 'rotate')}
				/>
			{/snippet}
		</ScreenBox>
	{/if}
	{#each interaction.guides as guide, index (index)}
		<ScreenGuide {editor} {guide} />
	{/each}
	{#if interaction.marquee}
		<rect
			class="marquee"
			x={interaction.marquee.x}
			y={interaction.marquee.y}
			width={interaction.marquee.width}
			height={interaction.marquee.height}
		/>
	{/if}
</svg>

<style>
	.overlay {
		position: absolute;
		inset: 0;
		inline-size: 100%;
		block-size: 100%;
		max-width: none;
		overflow: hidden;
		pointer-events: none;
	}

	.overlay :global(rect) {
		fill: none;
		vector-effect: non-scaling-stroke;
	}

	.overlay :global(.canvas-bounds) {
		stroke: var(--color-control-border);
		stroke-width: var(--border-width-thin);
		stroke-dasharray: var(--studio-dash);
	}

	.overlay :global(.hover-outline) {
		stroke: var(--color-accent);
		stroke-width: var(--border-width-thin);
	}

	.overlay :global(.selection-outline) {
		stroke: var(--color-accent);
		stroke-width: var(--border-width-thick);
	}

	.overlay :global(.selection-outline.readonly) {
		stroke: var(--color-text-muted);
		stroke-dasharray: var(--studio-dash);
	}

	.overlay :global(.group-outline) {
		stroke: var(--color-accent);
		stroke-width: var(--border-width-thin);
		stroke-dasharray: var(--studio-dash);
	}

	.overlay :global(.handle-frame) {
		stroke: none;
	}

	.marquee {
		fill: color-mix(in oklch, var(--color-accent) 12%, transparent);
		stroke: var(--color-accent);
		stroke-width: var(--border-width-thin);
	}
</style>
