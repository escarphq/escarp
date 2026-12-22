<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { listDocumentColors, replaceColor } from '#lib/features/documents/color-fields.ts';
	import type { Transaction } from '#lib/features/documents/operations.ts';
	import ColorField from '../inspector/ColorField.svelte';
	import { formatHex, joinFill, splitFill, type HexInput } from '../inspector/fill.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import PanelSection from '../ui/PanelSection.svelte';

	const { editor } = getStudioSession();

	const HEX_COLOR_LENGTH = 7;

	const colors = $derived(listDocumentColors(editor.store.committedDocument));
	let chosen = $state<string | undefined>();
	const selected = $derived(colors.find(({ color }) => color === chosen));
	const parts = $derived(selected && splitFill(selected.color));

	function resolveReplacement(input: HexInput, original: string): string {
		if (input.opacity !== undefined) return joinFill(input.color, input.opacity);
		return `${input.color}${original.slice(HEX_COLOR_LENGTH)}`.toLowerCase();
	}

	function buildReplacement(input: HexInput): Transaction | undefined {
		if (!selected) return undefined;
		const next = resolveReplacement(input, selected.color);
		return {
			label: m.studio_history_replace_color(),
			operations: replaceColor(editor.store.committedDocument, selected.color, next)
		};
	}

	function preview(color: string) {
		const transaction = buildReplacement({ color });
		if (transaction) editor.store.preview(transaction);
	}

	function commit(input: HexInput) {
		if (!selected) return;
		const next = resolveReplacement(input, selected.color);
		const transaction = buildReplacement(input);
		if (!transaction || !editor.store.commit(transaction)) return;
		chosen = next.toLowerCase();
	}
</script>

<PanelSection title={m.studio_palette_title()} note={m.studio_palette_note()}>
	{#if colors.length === 0}
		<p class="empty">{m.studio_palette_empty()}</p>
	{:else}
		<ul class="swatches">
			{#each colors as { color, uses } (color)}
				<li>
					<button
						type="button"
						class="swatch"
						style:--swatch-fill={color}
						aria-pressed={color === chosen}
						aria-label={m.studio_palette_swatch({ color: formatHex(color), count: uses })}
						onclick={() => (chosen = color === chosen ? undefined : color)}
					></button>
				</li>
			{/each}
		</ul>
		{#if selected && parts}
			<ColorField
				label={m.studio_palette_replace()}
				color={parts.color}
				fill={selected.color}
				onpreview={preview}
				oncancel={() => editor.store.cancelPreview()}
				oncommit={commit}
			/>
		{/if}
	{/if}
</PanelSection>

<style>
	.swatches {
		display: flex;
		flex-wrap: wrap;
		gap: var(--studio-gap-3);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.swatch {
		inline-size: var(--studio-control-height);
		block-size: var(--studio-control-height);
		padding: 0;
		border: 1px solid var(--studio-border-strong);
		border-radius: var(--studio-radius);
		background:
			linear-gradient(var(--swatch-fill), var(--swatch-fill)),
			repeating-conic-gradient(var(--studio-raised) 0 25%, var(--studio-panel) 0 50%) 0 0 / 0.5rem
				0.5rem;
		cursor: pointer;
	}

	.swatch[aria-pressed='true'] {
		outline: var(--studio-indicator-width) solid var(--studio-accent);
		outline-offset: 1px;
	}

	.swatch:focus-visible {
		outline: var(--focus-ring-width) solid var(--color-focus-ring);
		outline-offset: 1px;
	}

	.empty {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
	}
</style>
