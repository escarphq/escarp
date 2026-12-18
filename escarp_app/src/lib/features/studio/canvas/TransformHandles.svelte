<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { HANDLE_ATTRIBUTE, ROTATION_HANDLE } from './interaction.svelte.ts';
	import { RESIZE_HANDLES, resizeCursor } from './resize.ts';

	interface Props {
		width: number;
		height: number;
		rotation: number;
		resizable: boolean;
		rotatable: boolean;
	}

	const HANDLE_SIZE = 8;
	const ROTATION_HANDLE_OFFSET = 24;
	const ROTATION_HANDLE_RADIUS = 5;

	let { width, height, rotation, resizable, rotatable }: Props = $props();

	const rotationY = $derived(-height / 2 - ROTATION_HANDLE_OFFSET);
</script>

{#if rotatable}
	<line class="rotation-stem" x1="0" y1={-height / 2} x2="0" y2={rotationY} />
	<circle
		class="handle rotation-handle"
		cx="0"
		cy={rotationY}
		r={ROTATION_HANDLE_RADIUS}
		{...{ [HANDLE_ATTRIBUTE]: ROTATION_HANDLE }}
	/>
{/if}
{#if resizable}
	{#each RESIZE_HANDLES as handle (handle.id)}
		<rect
			class="handle"
			x={(handle.x * width) / 2 - HANDLE_SIZE / 2}
			y={(handle.y * height) / 2 - HANDLE_SIZE / 2}
			width={HANDLE_SIZE}
			height={HANDLE_SIZE}
			style:cursor={resizeCursor(handle, rotation)}
			{...{ [HANDLE_ATTRIBUTE]: handle.id }}
		/>
	{/each}
{/if}

<style>
	.handle {
		fill: var(--color-surface);
		stroke: var(--color-accent);
		stroke-width: var(--border-width-thin);
		pointer-events: all;
	}

	.rotation-handle {
		cursor: grab;
	}

	.rotation-stem {
		stroke: var(--color-accent);
		stroke-width: var(--border-width-thin);
	}
</style>
