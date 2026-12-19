<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { formatPathData } from '#lib/features/documents/paths.ts';
	import type { PathPoint } from '#lib/features/documents/types.ts';
	import type { CanvasEditor } from '../canvas/canvas-editor.svelte.ts';
	import type { Point } from '../canvas/geometry.ts';
	import type { Drawing } from './drawing.svelte.ts';
	import { transformPathPoints } from './path-geometry.ts';

	interface Props {
		editor: CanvasEditor;
		drawing: Drawing;
	}

	const ANCHOR_SIZE = 8;
	const HANDLE_RADIUS = 3.5;

	let { editor, drawing }: Props = $props();

	const active = $derived(drawing.penPath ?? drawing.editPath);
	const anchors = $derived(toScreenPath(active?.points ?? (drawing.start ? [drawing.start] : [])));
	const selectedIndex = $derived(drawing.tool === 'pen' ? anchors.length - 1 : drawing.pointIndex);
	const handles = $derived.by(() => {
		const anchor = selectedIndex === undefined ? undefined : anchors[selectedIndex];
		if (!anchor) return [];
		return [anchor.in, anchor.out].flatMap((handle) =>
			handle && (handle.x !== 0 || handle.y !== 0)
				? [{ from: anchor, to: { x: anchor.x + handle.x, y: anchor.y + handle.y } }]
				: []
		);
	});
	const rubberBand = $derived.by(() => {
		const last = anchors.at(-1);
		if (drawing.tool !== 'pen' || !last || !drawing.pointer) return undefined;
		const target = drawing.closing ? anchors[0] : editor.toScreen(drawing.pointer);
		return formatPathData([last, { x: target.x, y: target.y }], false);
	});
	const liveStroke = $derived(
		drawing.stroke.length > 0
			? formatPolyline([...drawing.stroke, drawing.stroke.at(-1)!])
			: undefined
	);

	function formatPolyline(points: readonly Point[]): string {
		return formatPathData(
			points.map((point) => ({ ...editor.toScreen(point) })),
			false
		);
	}

	function toScreenPath(points: readonly PathPoint[]): PathPoint[] {
		const scale = editor.screenScale;
		return transformPathPoints(
			points,
			(point) => editor.toScreen(point),
			(vector) => ({ x: vector.x * scale, y: vector.y * scale })
		);
	}
</script>

<svg class="drawing-overlay" aria-hidden="true">
	{#if liveStroke}
		<path
			class="live-stroke"
			d={liveStroke}
			stroke={drawing.style.stroke?.color ?? 'var(--studio-accent)'}
			stroke-width={(drawing.style.stroke?.width ?? 1) * editor.screenScale}
		/>
	{/if}
	{#if active}
		<path class="outline" d={formatPathData(anchors, active.closed)} />
	{/if}
	{#if rubberBand}
		<path class="outline pending" d={rubberBand} />
	{/if}
	{#each handles as { from, to }, index (index)}
		<line class="stem" x1={from.x} y1={from.y} x2={to.x} y2={to.y} />
		<circle class="knob" cx={to.x} cy={to.y} r={HANDLE_RADIUS} />
	{/each}
	{#each anchors as anchor, index (index)}
		<rect
			class={[
				'anchor',
				{ selected: index === selectedIndex, closing: drawing.closing && index === 0 }
			]}
			x={anchor.x - ANCHOR_SIZE / 2}
			y={anchor.y - ANCHOR_SIZE / 2}
			width={ANCHOR_SIZE}
			height={ANCHOR_SIZE}
			rx="1"
		/>
	{/each}
</svg>

<style>
	.drawing-overlay {
		position: absolute;
		inset: 0;
		z-index: var(--studio-layer-overlay);
		inline-size: 100%;
		block-size: 100%;
		max-width: none;
		overflow: hidden;
		pointer-events: none;
	}

	.live-stroke {
		fill: none;
		stroke-linecap: round;
		stroke-linejoin: round;
	}

	.outline,
	.stem {
		fill: none;
		stroke: var(--studio-accent);
		stroke-width: 1;
	}

	.pending {
		opacity: 0.6;
	}

	.anchor,
	.knob {
		fill: #ffffff;
		stroke: var(--studio-accent);
		stroke-width: 1;
	}

	.selected,
	.closing {
		fill: var(--studio-accent);
	}
</style>
