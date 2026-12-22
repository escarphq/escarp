<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { readPalette } from '../palette/swatches.ts';
	import SavedColorPicks from '../palette/SavedColorPicks.svelte';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import { tooltip } from '../ui/tooltip.ts';
	import { formatHex, parseHexInput, splitFill, type HexInput } from './fill.ts';

	interface Props {
		label: string;
		color: string | undefined;
		fill: string | undefined;
		placeholder?: string;
		disabled?: boolean;
		reason?: string;
		onpreview: (color: string) => void;
		oncancel: () => void;
		oncommit: (input: HexInput) => void;
		saved?: boolean;
	}

	const FALLBACK_PICKER_COLOR = '#000000';

	let {
		label,
		color,
		fill,
		placeholder = m.studio_color_mixed(),
		disabled = false,
		reason,
		onpreview,
		oncancel,
		oncommit,
		saved = true
	}: Props = $props();

	const { editor } = getStudioSession();

	const swatches = $derived(saved && !disabled ? readPalette(editor.store.document) : []);

	function applySwatch(swatchColor: string) {
		const parts = splitFill(swatchColor);
		if (parts) oncommit(parts);
	}

	const errorId = $props.id();

	let draft = $state<string | undefined>();
	let invalid = $state(false);
	let previewing = false;

	const displayed = $derived(draft ?? (color === undefined ? '' : formatHex(color)));

	function commitDraft() {
		if (draft === undefined) return;
		const parsed = parseHexInput(draft);
		if (!parsed) {
			invalid = true;
			return;
		}
		draft = undefined;
		invalid = false;
		if (parsed.color !== color || parsed.opacity !== undefined) oncommit(parsed);
	}

	function revert() {
		draft = undefined;
		invalid = false;
	}

	function handleKeydown(event: KeyboardEvent & { currentTarget: HTMLInputElement }) {
		if (event.key === 'Enter') {
			commitDraft();
			if (!invalid) event.currentTarget.select();
		} else if (event.key === 'Escape') {
			revert();
			event.currentTarget.blur();
		}
	}

	function previewPicked(value: string) {
		previewing = true;
		onpreview(value);
	}

	function commitPicked(value: string) {
		previewing = false;
		oncommit({ color: value });
	}

	function cancelPicking() {
		if (!previewing) return;
		previewing = false;
		oncancel();
	}
</script>

<div class="color-input">
	<div
		class={['color-field', { disabled, invalid }]}
		{@attach tooltip(disabled && reason ? { label, detail: reason } : undefined)}
	>
		<label class="swatch" style:--swatch-fill={fill ?? 'transparent'}>
			<span class="visually-hidden">{m.studio_color_picker({ label })}</span>
			<input
				type="color"
				value={color ?? FALLBACK_PICKER_COLOR}
				{disabled}
				oninput={(event) => previewPicked(event.currentTarget.value)}
				onchange={(event) => commitPicked(event.currentTarget.value)}
				onblur={cancelPicking}
			/>
		</label>
		<input
			class="hex"
			type="text"
			aria-label={m.studio_color_hex_value({ label })}
			aria-invalid={invalid || undefined}
			aria-describedby={invalid ? errorId : undefined}
			autocomplete="off"
			spellcheck="false"
			maxlength={9}
			value={displayed}
			placeholder={color === undefined ? placeholder : undefined}
			{disabled}
			oninput={(event) => {
				draft = event.currentTarget.value;
				invalid = false;
			}}
			onfocus={(event) => event.currentTarget.select()}
			onblur={() => {
				commitDraft();
				if (invalid) revert();
			}}
			onkeydown={handleKeydown}
		/>
	</div>
	{#if invalid}
		<p id={errorId} class="error">{m.studio_color_hex_error()}</p>
	{/if}
	{#if swatches.length > 0}
		<SavedColorPicks {label} {swatches} onpick={applySwatch} />
	{/if}
</div>

<style>
	.color-input {
		display: grid;
		gap: var(--studio-gap-2);
		min-inline-size: 0;
	}

	.color-field {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-3);
		min-inline-size: 0;
		block-size: var(--studio-field-height);
		padding-inline: calc(var(--studio-gap-3) - 1px) var(--studio-gap-3);
		border: 1px solid transparent;
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		transition:
			background-color var(--studio-duration) linear,
			box-shadow var(--studio-duration) linear;
	}

	.color-field:hover:not(.disabled) {
		background-color: var(--studio-field-hover);
	}

	.color-field:focus-within {
		background-color: var(--studio-field);
		box-shadow: inset 0 0 0 1px var(--studio-accent);
	}

	.invalid,
	.invalid:focus-within {
		box-shadow: inset 0 0 0 1px var(--studio-danger);
	}

	.swatch {
		position: relative;
		flex: none;
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
		overflow: hidden;
		border-radius: calc(var(--studio-radius) - 1px);
		background:
			linear-gradient(var(--swatch-fill), var(--swatch-fill)),
			repeating-conic-gradient(var(--studio-pressed) 0 25%, var(--studio-panel) 0 50%) 0 0 / 0.5rem
				0.5rem;
		box-shadow: inset 0 0 0 1px color-mix(in oklch, var(--studio-text) 16%, transparent);
	}

	.swatch input {
		position: absolute;
		inset: 0;
		inline-size: 100%;
		block-size: 100%;
		padding: 0;
		border: 0;
		opacity: 0;
	}

	.swatch:has(input:focus-visible) {
		outline: var(--border-width-thick) solid var(--studio-accent);
		outline-offset: 1px;
	}

	.hex {
		flex: 1;
		min-inline-size: 0;
		block-size: 100%;
		padding: 0;
		border: 0;
		background: none;
		color: var(--studio-text);
		font-size: var(--studio-font-size);
		font-variant-numeric: tabular-nums;
		outline: none;
	}

	.hex::placeholder {
		color: var(--studio-text-subtle);
	}

	.disabled {
		border-style: dashed;
		border-color: var(--studio-border-strong);
		background-color: transparent;
	}

	.disabled .hex {
		color: var(--studio-text-muted);
	}

	.disabled .swatch {
		opacity: 0.5;
	}

	.error {
		color: var(--studio-danger);
		font-size: var(--studio-font-size-sm);
	}
</style>
