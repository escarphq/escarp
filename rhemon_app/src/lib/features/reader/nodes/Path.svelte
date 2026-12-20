<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { formatPathData, resolvePath } from '#lib/features/documents/paths.ts';
	import { isDecorative } from '#lib/features/documents/tree.ts';
	import type { PathNode } from '#lib/features/documents/types.ts';
	import { findFrameLayouts, type NodeProps } from '../context.ts';
	import Frame from '../Frame.svelte';

	let { id, node, context }: NodeProps<PathNode> = $props();

	const path = $derived(resolvePath(node));
	const decorative = $derived(isDecorative(node));
</script>

{#if path}
	<Frame
		{id}
		frames={node.frames}
		layouts={findFrameLayouts(context, id)}
		trims={context.frameTrims.get(id)}
		kind="path"
		{decorative}
	>
		<svg
			viewBox="0 0 {path.width} {path.height}"
			preserveAspectRatio="none"
			role={decorative ? undefined : 'img'}
			aria-label={decorative ? undefined : String(node.alt)}
			style:--path-width={path.width}
			style:--path-height={path.height}
			style:--path-stroke-width={path.stroke?.width ?? 0}
		>
			<path
				d={formatPathData(path.points, path.closed)}
				fill={path.fill ?? 'none'}
				stroke={path.stroke?.color ?? 'none'}
				vector-effect="non-scaling-stroke"
			/>
		</svg>
	</Frame>
{/if}

<style>
	svg {
		--stroke-size: calc(var(--path-stroke-width) * var(--canvas-unit, 1px));

		overflow: visible;
		clip-path: inset(max(var(--stroke-size) / -2, -1 * var(--space-7)));
		stroke-linecap: round;
		stroke-linejoin: round;
		stroke-width: var(--stroke-size);
	}
</style>
