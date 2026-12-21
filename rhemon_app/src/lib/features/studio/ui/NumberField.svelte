<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { StudioIcon } from './icon.ts';
	import { tooltip } from './tooltip.ts';

	interface Props {
		label: string;
		prefix?: string;
		icon?: StudioIcon;
		value: number | undefined;
		base?: number;
		unit?: string;
		step?: number;
		largeStep?: number;
		min?: number;
		max?: number;
		precision?: number;
		placeholder?: string;
		disabled?: boolean;
		reason?: string;
		mixed?: boolean;
		onpreview?: (value: number) => void;
		oncancel?: () => void;
		oncommit?: (value: number) => void;
	}

	interface Scrub {
		startX: number;
		startValue: number;
		pointerId: number;
		previewed?: number;
	}

	const SCRUB_PIXELS_PER_STEP = 2;

	let {
		label,
		prefix,
		icon: Icon,
		value,
		base,
		unit,
		step = 1,
		largeStep = 10,
		min = -Infinity,
		max = Infinity,
		precision = 0,
		placeholder = '',
		disabled = false,
		reason,
		mixed = false,
		onpreview,
		oncancel,
		oncommit
	}: Props = $props();

	let draft = $state<string | undefined>();
	let scrub: Scrub | undefined;

	const start = $derived(value ?? base);
	const displayed = $derived(draft ?? (mixed || value === undefined ? '' : format(value)));

	function format(number: number): string {
		return Number(number.toFixed(precision)).toString();
	}

	function clamp(number: number): number {
		return Math.min(Math.max(number, min), max);
	}

	function roundToRange(number: number): number {
		return clamp(Number(number.toFixed(precision)));
	}

	function commit(number: number) {
		if (disabled || !Number.isFinite(number)) return;
		const next = roundToRange(number);
		if (next !== value) oncommit?.(next);
	}

	function commitDraft() {
		if (draft === undefined) return;
		const text = draft.trim().replace(',', '.');
		draft = undefined;
		if (text !== '') commit(Number(text));
	}

	function handleKeydown(event: KeyboardEvent) {
		if (event.key === 'Enter') {
			commitDraft();
			(event.currentTarget as HTMLInputElement).select();
			return;
		}
		if (event.key === 'Escape') {
			draft = undefined;
			(event.currentTarget as HTMLInputElement).blur();
			return;
		}
		if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return;
		event.preventDefault();
		const delta = (event.shiftKey ? largeStep : step) * (event.key === 'ArrowUp' ? 1 : -1);
		draft = undefined;
		commit((start ?? 0) + delta);
	}

	function startScrub(event: PointerEvent) {
		if (disabled || start === undefined || event.button !== 0) return;
		event.preventDefault();
		(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
		scrub = { startX: event.clientX, startValue: start, pointerId: event.pointerId };
	}

	function moveScrub(event: PointerEvent) {
		if (!scrub || event.pointerId !== scrub.pointerId) return;
		const steps = Math.round((event.clientX - scrub.startX) / SCRUB_PIXELS_PER_STEP);
		const next = scrub.startValue + steps * (event.shiftKey ? largeStep : step);
		if (!onpreview) {
			commit(next);
			return;
		}
		const previewed = roundToRange(next);
		if (previewed === (scrub.previewed ?? value)) return;
		scrub.previewed = previewed;
		onpreview(previewed);
	}

	function endScrub(event: PointerEvent) {
		if (scrub?.pointerId !== event.pointerId) return;
		const { previewed } = scrub;
		scrub = undefined;
		if (previewed !== undefined) oncommit?.(previewed);
	}

	function cancelScrub(event: PointerEvent) {
		if (scrub?.pointerId !== event.pointerId) return;
		const { previewed } = scrub;
		scrub = undefined;
		if (previewed !== undefined) oncancel?.();
	}
</script>

<label
	class={['number-field', { disabled, mixed }]}
	{@attach tooltip(disabled && reason ? { label, detail: reason } : undefined)}
>
	<span
		class={['affix', { scrubbable: !disabled && start !== undefined }]}
		aria-hidden="true"
		onpointerdown={startScrub}
		onpointermove={moveScrub}
		onpointerup={endScrub}
		onpointercancel={cancelScrub}
	>
		{#if Icon}
			<Icon class="studio-icon" aria-hidden="true" />
		{:else}
			{prefix ?? label.slice(0, 1)}
		{/if}
	</span>
	<span class="visually-hidden">{label}</span>
	<input
		type="text"
		inputmode="decimal"
		autocomplete="off"
		spellcheck="false"
		value={displayed}
		placeholder={mixed ? m.studio_color_mixed() : placeholder}
		{disabled}
		oninput={(event) => (draft = event.currentTarget.value)}
		onfocus={(event) => event.currentTarget.select()}
		onblur={commitDraft}
		onkeydown={handleKeydown}
	/>
	{#if unit && !mixed}
		<span class="unit" aria-hidden="true">{unit}</span>
	{/if}
</label>

<style>
	.number-field {
		display: flex;
		align-items: center;
		min-inline-size: 0;
		block-size: var(--studio-field-height);
		border: 1px solid transparent;
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		transition:
			background-color var(--studio-duration) linear,
			box-shadow var(--studio-duration) linear;
	}

	.number-field:hover:not(.disabled) {
		background-color: var(--studio-field-hover);
	}

	.number-field:focus-within {
		background-color: var(--studio-field);
		box-shadow: inset 0 0 0 1px var(--studio-accent);
	}

	.affix {
		display: grid;
		place-items: center;
		flex: none;
		inline-size: var(--studio-field-height);
		block-size: 100%;
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		user-select: none;
		transition: color var(--studio-duration) linear;
	}

	.affix :global(.studio-icon) {
		inline-size: var(--studio-font-size);
		block-size: var(--studio-font-size);
	}

	.scrubbable {
		cursor: ew-resize;
	}

	.scrubbable:hover {
		color: var(--studio-text);
	}

	input {
		flex: 1;
		min-inline-size: 0;
		block-size: 100%;
		padding: 0 var(--studio-gap-3) 0 0;
		border: 0;
		background: none;
		color: var(--studio-text);
		font-size: var(--studio-font-size);
		font-variant-numeric: tabular-nums;
		outline: none;
	}

	input::placeholder {
		color: var(--studio-text-subtle);
	}

	.unit {
		flex: none;
		padding-inline-end: var(--studio-gap-3);
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		user-select: none;
	}

	.disabled {
		border-style: dashed;
		border-color: var(--studio-border-strong);
		background-color: transparent;
	}

	.disabled input {
		color: var(--studio-text-muted);
	}

	.disabled .affix,
	.disabled .unit,
	.disabled input::placeholder {
		color: var(--studio-text-disabled);
	}
</style>
