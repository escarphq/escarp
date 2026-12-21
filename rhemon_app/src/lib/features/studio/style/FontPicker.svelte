<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { FontFamily } from '#lib/features/documents/types.ts';
	import { FONT_OPTIONS } from './fonts.ts';
	import { moveRadioFocus } from './radio-keys.ts';

	interface Props {
		value: FontFamily | undefined;
		onchange: (font: FontFamily) => void;
	}

	let { value, onchange }: Props = $props();

	const focusable = $derived(value ?? FONT_OPTIONS[0].font);
</script>

<div
	class="fonts"
	role="radiogroup"
	aria-label={m.studio_typography_font()}
	tabindex="-1"
	onkeydown={moveRadioFocus}
>
	{#each FONT_OPTIONS as { font, describe, family } (font)}
		<button
			type="button"
			role="radio"
			class="font"
			aria-checked={value === font}
			tabindex={font === focusable ? 0 : -1}
			onclick={() => onchange(font)}
		>
			<span class="sample" style:font-family={family} aria-hidden="true">Ag</span>
			<span class="name">{describe()}</span>
		</button>
	{/each}
</div>

<style>
	.fonts {
		display: grid;
		grid-template-columns: repeat(4, minmax(0, 1fr));
		gap: var(--studio-gap-2);
	}

	.font {
		display: grid;
		justify-items: center;
		gap: var(--studio-gap-1);
		min-inline-size: 0;
		padding: var(--studio-gap-3) var(--studio-gap-1);
		border: 1px solid transparent;
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		color: var(--studio-text-muted);
	}

	.font:hover {
		background-color: var(--studio-field-hover);
		color: var(--studio-text);
	}

	.font[aria-checked='true'] {
		border-color: var(--studio-accent);
		color: var(--studio-text);
	}

	.sample {
		font-size: var(--font-size-lg);
		line-height: var(--line-height-snug);
	}

	.name {
		font-size: var(--studio-font-size-xs);
	}
</style>
