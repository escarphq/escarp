<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import {
		CONNECTOR_SIDES,
		findAnchor,
		type ConnectorPoint
	} from '#lib/features/documents/connector-geometry.ts';
	import ConnectorDrawing from '#lib/features/reader/ConnectorDrawing.svelte';
	import type { CanvasEditor } from '../canvas/canvas-editor.svelte.ts';
	import ScreenBox from '../canvas/view/ScreenBox.svelte';
	import type { ConnectorTarget, ConnectorTool } from './connector-tool.svelte.ts';

	interface Props {
		editor: CanvasEditor;
		connecting: ConnectorTool;
	}

	const POINT_RADIUS = 4;

	let { editor, connecting }: Props = $props();

	const origin = $derived(editor.toScreen({ x: 0, y: 0 }));
	const transform = $derived(`translate(${origin.x} ${origin.y}) scale(${editor.screenScale})`);
	const selected = $derived(
		editor.selectedIds.flatMap((id) => {
			const geometry = editor.connectors.get(id);
			return geometry ? [{ id, line: geometry.line }] : [];
		})
	);
	const hovered = $derived(
		editor.hoveredId === undefined || editor.selection.has(editor.hoveredId)
			? undefined
			: editor.connectors.get(editor.hoveredId)?.line
	);
	const ends = $derived.by(() => {
		const single = connecting.selected;
		if (!single || !editor.can(single.id, 'delete') || connecting.preview) return [];
		const { points } = single.geometry;
		return [points[0], points[points.length - 1]].map(toScreen);
	});
	const targets = $derived(
		[connecting.source, connecting.target].filter((target) => target !== undefined)
	);

	function toScreen(point: ConnectorPoint): ConnectorPoint {
		return editor.toScreen(point);
	}

	function listAnchors({ id, side }: ConnectorTarget) {
		const box = connecting.boxes?.get(id);
		if (!box) return [];
		return CONNECTOR_SIDES.map((candidate) => ({
			side: candidate,
			chosen: candidate === side,
			point: toScreen(findAnchor(box, candidate))
		}));
	}
</script>

<svg class="connector-overlay" aria-hidden="true">
	<g {transform}>
		{#if hovered}
			<path class="line hovered" d={hovered} />
		{/if}
		{#each selected as { id, line } (id)}
			<path class="line halo" d={line} />
			<path class="line" d={line} />
		{/each}
		{#if connecting.preview}
			<ConnectorDrawing geometry={connecting.preview.geometry} stroke={connecting.preview.stroke} />
		{/if}
	</g>
	{#each ends as { x, y }, index (index)}
		<circle class="end" cx={x} cy={y} r={POINT_RADIUS} />
	{/each}
	{#each targets as target, index (index)}
		{@const box = editor.boxes.get(target.id)}
		{#if box}
			<ScreenBox {editor} {box} class="target-outline" />
		{/if}
		{#each listAnchors(target) as { side, chosen, point } (side)}
			<circle class={['anchor', { chosen }]} cx={point.x} cy={point.y} r={POINT_RADIUS} />
		{/each}
	{/each}
</svg>

<style>
	.connector-overlay {
		position: absolute;
		inset: 0;
		z-index: var(--studio-layer-overlay);
		inline-size: 100%;
		block-size: 100%;
		max-width: none;
		overflow: hidden;
		pointer-events: none;
	}

	.line {
		fill: none;
		stroke: var(--studio-accent);
		stroke-width: 1;
		vector-effect: non-scaling-stroke;
	}

	.hovered {
		opacity: 0.7;
	}

	.halo {
		stroke-width: 7;
		stroke-linecap: round;
		opacity: 0.3;
	}

	.connector-overlay :global(.target-outline) {
		fill: none;
		stroke: var(--studio-accent);
		stroke-width: 1;
	}

	.end,
	.anchor {
		fill: #ffffff;
		stroke: var(--studio-accent);
		stroke-width: 1.5;
	}

	.end {
		pointer-events: all;
		cursor: grab;
	}

	.chosen {
		fill: var(--studio-accent);
	}
</style>
