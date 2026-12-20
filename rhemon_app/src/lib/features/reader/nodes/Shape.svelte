<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveColor } from '#lib/features/documents/colors.ts';
	import { isShapeKind } from '#lib/features/documents/shapes.ts';
	import type { ShapeNode } from '#lib/features/documents/types.ts';
	import { findFrameLayouts, type NodeProps } from '../context.ts';
	import Frame from '../Frame.svelte';

	let { id, node, context }: NodeProps<ShapeNode> = $props();

	const fill = $derived(resolveColor(node.fill));
	const shape = $derived(isShapeKind(node.shape) ? node.shape : undefined);
</script>

{#if fill && shape}
	<Frame
		{id}
		frames={node.frames}
		layouts={findFrameLayouts(context, id)}
		trims={context.frameTrims.get(id)}
		kind="decoration"
	>
		<div class={['shape', shape]} style:--shape-fill={fill}></div>
	</Frame>
{/if}

<style>
	.shape {
		background-color: var(--shape-fill);
	}

	.ellipse {
		border-radius: 50%;
	}
</style>
