<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveColor } from '#lib/features/documents/colors.ts';
	import { resolveNodeStyle } from '#lib/features/documents/node-style.ts';
	import { isShapeKind, SHAPE_POINTS } from '#lib/features/documents/shapes.ts';
	import type { ShapeNode } from '#lib/features/documents/types.ts';
	import { formatPolygon, isPolygon } from '../box-style.ts';
	import BoxPaint from '../BoxPaint.svelte';
	import { findFrameLayouts, type NodeProps } from '../context.ts';
	import Frame from '../Frame.svelte';

	let { id, node, context }: NodeProps<ShapeNode> = $props();

	const fill = $derived(resolveColor(node.fill));
	const shape = $derived(isShapeKind(node.shape) ? node.shape : undefined);
	const polygon = $derived(isPolygon(shape) ? shape : undefined);
	const { background, border } = $derived(resolveNodeStyle(node));
</script>

{#if fill && shape}
	<Frame {id} {node} {context} kind="decoration">
		<div
			class={['shape', shape, { outline: border && !polygon }]}
			style:--shape-fill={fill}
			style:clip-path={polygon && formatPolygon(polygon)}
		>
			{#if background?.gradient || background?.image}
				<BoxPaint
					paint={background}
					{context}
					frames={node.frames}
					layouts={findFrameLayouts(context, id)}
				/>
			{/if}
			{#if border && polygon}
				<svg class={['polygon-border', border.line]} viewBox="0 0 1 1" preserveAspectRatio="none">
					<polygon points={SHAPE_POINTS[polygon].map((point) => point.join(',')).join(' ')} />
				</svg>
			{/if}
		</div>
	</Frame>
{/if}

<style>
	.shape {
		position: relative;
		isolation: isolate;
		border-radius: var(--node-radius);
		background-color: var(--shape-fill);
		box-shadow: var(--node-shadow);
	}

	.ellipse {
		border-radius: 50%;
	}

	.polygon-border {
		position: absolute;
		inset: 0;
		inline-size: 100%;
		block-size: 100%;
		fill: none;
		stroke: var(--node-border-color);
		stroke-width: calc(2 * var(--box-border-width));
	}

	.dashed {
		stroke-dasharray: calc(3 * var(--box-border-width)) calc(2 * var(--box-border-width));
	}

	.dotted {
		stroke-dasharray: var(--box-border-width);
	}

	polygon {
		vector-effect: non-scaling-stroke;
	}
</style>
