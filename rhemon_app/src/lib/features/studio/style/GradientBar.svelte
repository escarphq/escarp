<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { tick } from 'svelte';
	import type { Gradient } from '#lib/features/documents/types.ts';
	import { addStop, moveStop, removeStop, type StopEdit } from './gradient-edit.ts';
	import { readPointerShare, trackPointerDrag } from './pointer-drag.ts';

	interface Props {
		gradient: Gradient;
		selected: number;
		onselect: (index: number) => void;
		onpreview: (gradient: Gradient) => void;
		oncancel: () => void;
		oncommit: (gradient: Gradient) => void;
	}

	const PERCENT = 100;
	const STEP = 0.01;
	const LARGE_STEP = 0.1;
	const KEY_STEPS: Readonly<Record<string, number>> = {
		ArrowRight: 1,
		ArrowUp: 1,
		ArrowLeft: -1,
		ArrowDown: -1
	};

	let { gradient, selected, onselect, onpreview, oncancel, oncommit }: Props = $props();

	let bar: HTMLElement | undefined = $state();

	const ramp = $derived(
		`linear-gradient(to right, ${gradient.stops
			.map(({ color, position }) => `${color} ${position * PERCENT}%`)
			.join(', ')})`
	);

	async function focusStop(index: number) {
		await tick();
		bar?.querySelectorAll<HTMLElement>('[role="slider"]')[index]?.focus();
	}

	function dragStop(event: PointerEvent, origin: StopEdit, added: boolean) {
		if (!bar) return;
		const previous = selected;
		let edit = origin;
		let changed = added;
		onselect(origin.index);
		if (added) onpreview(origin.gradient);
		void focusStop(origin.index);
		trackPointerDrag(event, bar, {
			onmove: ({ x }) => {
				edit = moveStop(origin.gradient, origin.index, x);
				changed = true;
				onselect(edit.index);
				onpreview(edit.gradient);
			},
			onend: () => {
				if (changed) oncommit(edit.gradient);
				void focusStop(edit.index);
			},
			oncancel: () => {
				onselect(added ? previous : origin.index);
				oncancel();
			}
		});
	}

	function grabStop(event: PointerEvent, index: number) {
		if (event.button !== 0) return;
		event.preventDefault();
		event.stopPropagation();
		dragStop(event, { gradient, index }, false);
	}

	function insertStop(event: PointerEvent) {
		if (event.button !== 0 || !bar) return;
		event.preventDefault();
		const edit = addStop(gradient, readPointerShare(event, bar).x);
		if (edit) dragStop(event, edit, true);
	}

	function apply(edit: StopEdit | undefined) {
		if (!edit) return;
		onselect(edit.index);
		oncommit(edit.gradient);
		void focusStop(edit.index);
	}

	function findKeyTarget(event: KeyboardEvent, position: number): number | undefined {
		if (event.key === 'Home') return 0;
		if (event.key === 'End') return 1;
		if (!Object.hasOwn(KEY_STEPS, event.key)) return undefined;
		return position + KEY_STEPS[event.key] * (event.shiftKey ? LARGE_STEP : STEP);
	}

	function handleKeydown(event: KeyboardEvent, index: number) {
		if (event.ctrlKey || event.metaKey || event.altKey) return;
		if (event.key === 'Delete' || event.key === 'Backspace') {
			event.preventDefault();
			apply(removeStop(gradient, index));
			return;
		}
		const target = findKeyTarget(event, gradient.stops[index].position);
		if (target === undefined) return;
		event.preventDefault();
		apply(moveStop(gradient, index, target));
	}
</script>

<div
	class="bar"
	role="group"
	aria-label={m.studio_gradient_stops()}
	bind:this={bar}
	style:--ramp={ramp}
	onpointerdown={insertStop}
>
	{#each gradient.stops as stop, index (index)}
		{@const position = Math.round(stop.position * PERCENT)}
		<span
			class={['stop', { selected: index === selected }]}
			role="slider"
			tabindex="0"
			aria-label={m.studio_gradient_stop({ index: index + 1 })}
			aria-valuemin={0}
			aria-valuemax={PERCENT}
			aria-valuenow={position}
			aria-valuetext={m.studio_gradient_stop_value({ position, color: stop.color })}
			style:inset-inline-start="{stop.position * PERCENT}%"
			style:--stop-color={stop.color}
			onpointerdown={(event) => grabStop(event, index)}
			onfocus={() => onselect(index)}
			onkeydown={(event) => handleKeydown(event, index)}
		></span>
	{/each}
</div>

<style>
	.bar {
		--stop-size: var(--studio-icon-size-sm);

		position: relative;
		block-size: var(--studio-field-height);
		margin-inline: calc(var(--stop-size) / 2);
		cursor: copy;
		touch-action: none;
	}

	.bar::before {
		content: '';
		position: absolute;
		inset: var(--studio-gap-2) calc(var(--stop-size) / -2);
		border-inline: calc(var(--stop-size) / 2) solid transparent;
		border-radius: var(--studio-radius);
		background:
			var(--ramp) padding-box,
			repeating-conic-gradient(var(--studio-pressed) 0 25%, var(--studio-panel) 0 50%) 0 0 / 0.5rem
				0.5rem border-box;
	}

	.stop {
		position: absolute;
		inset-block: 0;
		inline-size: var(--stop-size);
		margin-inline-start: calc(var(--stop-size) / -2);
		border: var(--studio-indicator-width) solid var(--studio-panel);
		border-radius: var(--studio-radius);
		background: linear-gradient(var(--stop-color), var(--stop-color)) var(--studio-panel);
		box-shadow: 0 0 0 1px var(--studio-text-subtle);
		cursor: ew-resize;
		outline: none;
		touch-action: none;
	}

	.selected {
		z-index: 1;
		box-shadow: 0 0 0 1px var(--studio-accent);
	}

	.stop:focus-visible {
		box-shadow: 0 0 0 var(--studio-indicator-width) var(--studio-accent);
	}
</style>
