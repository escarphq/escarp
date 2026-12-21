<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { NodeId } from '#lib/features/documents/types.ts';
	import type { CanvasEditor } from '../canvas-editor.svelte.ts';
	import { boundingRect, unionRects } from '../geometry.ts';
	import type { CanvasInteraction } from '../interaction.svelte.ts';
	import ScreenBox from './ScreenBox.svelte';
	import SnapGuide from './SnapGuide.svelte';
	import TransformHandles from './TransformHandles.svelte';

	interface Props {
		editor: CanvasEditor;
		interaction: CanvasInteraction;
		editingId: NodeId | undefined;
		quiet?: boolean;
	}

	const SIZE_BADGE_OFFSET = 8;

	let { editor, interaction, editingId, quiet = false }: Props = $props();

	const hoveredBox = $derived(
		editor.hoveredId !== undefined &&
			!editor.selectedIds.includes(editor.hoveredId) &&
			!editor.connectors.has(editor.hoveredId)
			? editor.boxes.get(editor.hoveredId)
			: undefined
	);
	const selectedBoxes = $derived(
		editor.selectedIds.flatMap((id) => {
			const box = editor.boxes.get(id);
			return box ? [{ id, box }] : [];
		})
	);
	const selectionBounds = $derived(unionRects(selectedBoxes.map(({ box }) => boundingRect(box))));
	const groupBox = $derived(
		selectedBoxes.length > 1 && selectionBounds ? { ...selectionBounds, rotation: 0 } : undefined
	);
	const elementBoxes = $derived(selectedBoxes.filter(({ id }) => !editor.connectors.has(id)));
	const single = $derived(
		selectedBoxes.length === 1 && selectedBoxes[0].id !== editingId ? selectedBoxes[0] : undefined
	);
	const sizeBadge = $derived.by(() => {
		if (!selectionBounds || elementBoxes.length === 0) return undefined;
		const bottom = editor.toScreen({
			x: selectionBounds.x + selectionBounds.width / 2,
			y: selectionBounds.y + selectionBounds.height
		});
		const box = single?.box ?? selectionBounds;
		return {
			x: Math.round(bottom.x),
			y: Math.round(bottom.y + SIZE_BADGE_OFFSET),
			text: `${Math.round(box.width)} × ${Math.round(box.height)}`
		};
	});
</script>

<svg class="overlay" aria-hidden="true">
	{#if hoveredBox && !quiet}
		<ScreenBox {editor} box={hoveredBox} class="hover-outline" />
	{/if}
	{#if groupBox}
		<ScreenBox {editor} box={groupBox} class="group-outline" />
	{/if}
	{#each elementBoxes as { id, box } (id)}
		<ScreenBox
			{editor}
			{box}
			class={editor.can(id, 'move') ? 'selection-outline' : 'selection-outline readonly'}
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
		<SnapGuide {editor} {guide} />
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

{#if sizeBadge && !quiet}
	<span class="size-badge" style:left="{sizeBadge.x}px" style:top="{sizeBadge.y}px">
		{sizeBadge.text}
	</span>
{/if}

<style>
	.overlay {
		position: absolute;
		inset: 0;
		z-index: var(--studio-layer-overlay);
		inline-size: 100%;
		block-size: 100%;
		max-width: none;
		overflow: hidden;
		pointer-events: none;
	}

	.overlay :global(rect) {
		fill: none;
	}

	.overlay :global(.hover-outline) {
		stroke: var(--studio-accent);
		stroke-width: 1;
		opacity: 0.7;
	}

	.overlay :global(.selection-outline) {
		stroke: var(--studio-accent);
		stroke-width: 1;
	}

	.overlay :global(.selection-outline.readonly) {
		stroke: var(--studio-text-muted);
		stroke-dasharray: var(--studio-dash);
	}

	.overlay :global(.group-outline) {
		stroke: var(--studio-accent);
		stroke-width: 1;
		stroke-dasharray: var(--studio-dash);
	}

	.overlay :global(.handle-frame) {
		stroke: none;
	}

	.marquee {
		fill: color-mix(in oklch, var(--studio-accent) 10%, transparent);
		stroke: var(--studio-accent);
		stroke-width: 1;
	}

	.size-badge {
		position: absolute;
		z-index: var(--studio-layer-overlay);
		padding: 0.0625rem var(--studio-gap-3);
		border-radius: var(--studio-radius);
		background-color: var(--studio-accent);
		color: var(--studio-on-accent);
		font-size: var(--studio-font-size-xs);
		line-height: 1.4;
		white-space: nowrap;
		transform: translateX(-50%);
		pointer-events: none;
	}
</style>
