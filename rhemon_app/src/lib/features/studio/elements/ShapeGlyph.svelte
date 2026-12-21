<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { SHAPE_POINTS } from '#lib/features/documents/shapes.ts';
	import type { ShapeKind } from '#lib/features/documents/types.ts';

	interface Props {
		shape: ShapeKind;
	}

	let { shape }: Props = $props();
</script>

<svg viewBox="0 0 1 1" aria-hidden="true">
	{#if shape === 'rectangle'}
		<rect width="1" height="1" />
	{:else if shape === 'ellipse'}
		<circle cx="0.5" cy="0.5" r="0.5" />
	{:else}
		<polygon points={SHAPE_POINTS[shape].map((point) => point.join(',')).join(' ')} />
	{/if}
</svg>

<style>
	svg {
		inline-size: var(--studio-icon-size);
		block-size: var(--studio-icon-size);
		fill: currentcolor;
	}
</style>
