<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { Point } from '../canvas/geometry.ts';
	import { toShare } from './gradient-edit.ts';
	import { readPointerShare, trackPointerDrag } from './pointer-drag.ts';

	interface Props {
		x: number;
		y: number;
		aspectRatio?: number;
		children: Snippet;
		onpreview: (point: Point) => void;
		oncancel: () => void;
		oncommit: (point: Point) => void;
	}

	const PERCENT = 100;
	const DEFAULT_ASPECT_RATIO = 2;

	let {
		x,
		y,
		aspectRatio = DEFAULT_ASPECT_RATIO,
		children,
		onpreview,
		oncancel,
		oncommit
	}: Props = $props();

	let pad: HTMLElement | undefined = $state();

	function toPoint(share: Point): Point {
		return { x: toShare(share.x), y: toShare(share.y) };
	}

	function place(event: PointerEvent) {
		if (event.button !== 0 || !pad) return;
		event.preventDefault();
		let placed = toPoint(readPointerShare(event, pad));
		onpreview(placed);
		trackPointerDrag(event, pad, {
			onmove: (share) => {
				placed = toPoint(share);
				onpreview(placed);
			},
			onend: () => oncommit(placed),
			oncancel
		});
	}
</script>

<div
	class="pad"
	aria-hidden="true"
	bind:this={pad}
	style:--pad-ratio={aspectRatio}
	onpointerdown={place}
>
	{@render children()}
	<span class="point" style:left="{x * PERCENT}%" style:top="{y * PERCENT}%"></span>
</div>

<style>
	.pad {
		--pad-height: 8rem;

		position: relative;
		justify-self: center;
		inline-size: min(100%, var(--pad-height) * var(--pad-ratio));
		aspect-ratio: var(--pad-ratio);
		border-radius: var(--studio-radius);
		background: repeating-conic-gradient(var(--studio-pressed) 0 25%, var(--studio-panel) 0 50%) 0
			0 / 0.5rem 0.5rem;
		cursor: crosshair;
		touch-action: none;
	}

	.point {
		position: absolute;
		inline-size: var(--studio-icon-size-xs);
		block-size: var(--studio-icon-size-xs);
		border: var(--studio-indicator-width) solid var(--studio-on-accent);
		border-radius: 50%;
		background-color: var(--studio-accent);
		box-shadow: 0 0 0 1px color-mix(in oklab, var(--studio-app) 60%, transparent);
		translate: -50% -50%;
		pointer-events: none;
	}
</style>
