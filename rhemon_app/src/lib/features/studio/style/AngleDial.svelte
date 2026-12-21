<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { normalizeAngle } from './gradient-edit.ts';
	import { trackPointerDrag } from './pointer-drag.ts';

	interface Props {
		angle: number;
		onpreview: (angle: number) => void;
		oncancel: () => void;
		oncommit: (angle: number) => void;
	}

	const DEGREES_PER_RADIAN = 180 / Math.PI;
	const SNAP_ANGLE = 15;

	let { angle, onpreview, oncancel, oncommit }: Props = $props();

	let dial: HTMLElement | undefined = $state();

	function snapAngle(degrees: number): number {
		return Math.round(degrees / SNAP_ANGLE) * SNAP_ANGLE;
	}

	function turn(event: PointerEvent) {
		if (event.button !== 0 || !dial) return;
		event.preventDefault();
		let turned: number | undefined;
		trackPointerDrag(event, dial, {
			onmove: ({ x, y }, { shiftKey }) => {
				const degrees = Math.atan2(x - 0.5, 0.5 - y) * DEGREES_PER_RADIAN;
				turned = normalizeAngle(shiftKey ? snapAngle(degrees) : degrees);
				onpreview(turned);
			},
			onend: () => {
				if (turned !== undefined) oncommit(turned);
			},
			oncancel
		});
	}
</script>

<div class="dial" aria-hidden="true" bind:this={dial} onpointerdown={turn}>
	<span class="hand" style:rotate="{angle}deg"></span>
</div>

<style>
	.dial {
		position: relative;
		inline-size: var(--studio-field-height);
		block-size: var(--studio-field-height);
		border: 1px solid var(--studio-border-strong);
		border-radius: 50%;
		background-color: var(--studio-field);
		cursor: grab;
		touch-action: none;
	}

	.dial:active {
		cursor: grabbing;
	}

	.hand {
		position: absolute;
		inset: 0;
	}

	.hand::after {
		content: '';
		position: absolute;
		inset-block-start: var(--studio-gap-1);
		inset-inline-start: calc(50% - var(--studio-gap-1));
		inline-size: var(--studio-gap-2);
		block-size: var(--studio-gap-2);
		border-radius: 50%;
		background-color: var(--studio-accent);
	}
</style>
