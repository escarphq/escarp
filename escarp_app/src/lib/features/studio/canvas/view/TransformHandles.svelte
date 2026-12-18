<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { HANDLE_ATTRIBUTE, ROTATION_HANDLE } from '../interaction.svelte.ts';
	import { RESIZE_HANDLES, resizeCursor } from '../resize.ts';

	interface Props {
		width: number;
		height: number;
		rotation: number;
		resizable: boolean;
		rotatable: boolean;
	}

	const HANDLE_SIZE = 8;
	const ROTATION_HANDLE_OFFSET = 20;
	const ROTATION_HANDLE_RADIUS = 4;
	const MIN_SIDE_FOR_EDGE_HANDLES = 28;

	let { width, height, rotation, resizable, rotatable }: Props = $props();

	const rotationY = $derived(-height / 2 - ROTATION_HANDLE_OFFSET);
	const middleX = $derived(Math.round(width / 2) - width / 2);
	const middleY = $derived(Math.round(height / 2) - height / 2);

	function handleCenter(direction: number, size: number, middle: number): number {
		return direction === 0 ? middle : (direction * size) / 2;
	}
	const handles = $derived(
		RESIZE_HANDLES.filter(
			(handle) =>
				(handle.x !== 0 && handle.y !== 0) ||
				(handle.x === 0 ? width : height) >= MIN_SIDE_FOR_EDGE_HANDLES
		)
	);
</script>

{#if rotatable}
	<line class="rotation-stem" x1={middleX} y1={-height / 2} x2={middleX} y2={rotationY} />
	<circle
		class="handle rotation-handle"
		cx={middleX}
		cy={rotationY}
		r={ROTATION_HANDLE_RADIUS}
		{...{ [HANDLE_ATTRIBUTE]: ROTATION_HANDLE }}
	/>
{/if}
{#if resizable}
	{#each handles as handle (handle.id)}
		<rect
			class="handle"
			x={handleCenter(handle.x, width, middleX) - HANDLE_SIZE / 2}
			y={handleCenter(handle.y, height, middleY) - HANDLE_SIZE / 2}
			width={HANDLE_SIZE}
			height={HANDLE_SIZE}
			rx="1"
			style:cursor={resizeCursor(handle, rotation)}
			{...{ [HANDLE_ATTRIBUTE]: handle.id }}
		/>
	{/each}
{/if}

<style>
	.handle {
		fill: #ffffff;
		stroke: var(--studio-accent);
		stroke-width: 1;
		pointer-events: all;
	}

	.rotation-handle {
		cursor: grab;
	}

	.rotation-stem {
		stroke: var(--studio-accent);
		stroke-width: 1;
	}
</style>
