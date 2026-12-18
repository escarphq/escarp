<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	interface Props {
		label: string;
		value: number;
		min: number;
		max: number;
		edge: 'start' | 'end';
		onchange: (value: number) => void;
	}

	const KEYBOARD_STEP = 16;

	let { label, value, min, max, edge, onchange }: Props = $props();

	let drag: { startX: number; startValue: number; pointerId: number } | undefined;
	let dragging = $state(false);

	function clamp(number: number): number {
		return Math.round(Math.min(Math.max(number, min), max));
	}

	function start(event: PointerEvent) {
		if (event.button !== 0) return;
		event.preventDefault();
		(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
		drag = { startX: event.clientX, startValue: value, pointerId: event.pointerId };
		dragging = true;
	}

	function move(event: PointerEvent) {
		if (!drag || drag.pointerId !== event.pointerId) return;
		const delta = event.clientX - drag.startX;
		onchange(clamp(drag.startValue + (edge === 'end' ? delta : -delta)));
	}

	function end(event: PointerEvent) {
		if (drag?.pointerId !== event.pointerId) return;
		drag = undefined;
		dragging = false;
	}

	function handleKeydown(event: KeyboardEvent) {
		const direction = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
		if (direction === undefined) return;
		event.preventDefault();
		onchange(clamp(value + direction * KEYBOARD_STEP * (edge === 'end' ? 1 : -1)));
	}
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
	class={['splitter', edge, { dragging }]}
	role="separator"
	aria-orientation="vertical"
	aria-label={label}
	aria-valuemin={min}
	aria-valuemax={max}
	aria-valuenow={value}
	tabindex="0"
	onpointerdown={start}
	onpointermove={move}
	onpointerup={end}
	onpointercancel={end}
	onkeydown={handleKeydown}
></div>

<style>
	.splitter {
		position: absolute;
		inset-block: 0;
		z-index: var(--studio-layer-chrome);
		inline-size: 0.375rem;
		cursor: col-resize;
		touch-action: none;
	}

	.end {
		inset-inline-end: -0.1875rem;
	}

	.start {
		inset-inline-start: -0.1875rem;
	}

	.splitter::after {
		position: absolute;
		inset-block: 0;
		inset-inline-start: calc(50% - 1px);
		inline-size: 2px;
		background-color: transparent;
		content: '';
		transition: background-color var(--studio-duration) linear;
	}

	.splitter:hover::after,
	.splitter:focus-visible::after,
	.dragging::after {
		background-color: var(--studio-accent);
	}

	.splitter:focus-visible {
		outline: none;
	}
</style>
