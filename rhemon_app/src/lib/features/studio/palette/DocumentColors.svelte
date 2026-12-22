<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import {
		listDocumentColors,
		normalizeColor,
		replaceColor
	} from '#lib/features/documents/color-fields.ts';
	import { generateUuidV7 } from '#lib/features/documents/ids.ts';
	import { MAX_PALETTE_SWATCHES, MAX_SWATCH_NAME_LENGTH } from '#lib/features/documents/limits.ts';
	import type { Operation } from '#lib/features/documents/operations.ts';
	import ColorField from '../inspector/ColorField.svelte';
	import { formatHex, joinFill, splitFill, type HexInput } from '../inspector/fill.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import FieldRow from '../ui/FieldRow.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import TextField from '../ui/TextField.svelte';
	import { tooltip } from '../ui/tooltip.ts';
	import {
		canSaveSwatch,
		findSavedSwatch,
		readPalette,
		recolorSwatch,
		removeSwatch,
		renameSwatch,
		saveSwatch
	} from './swatches.ts';

	type Choice = { kind: 'saved'; id: string } | { kind: 'used'; color: string };

	const { editor } = getStudioSession();

	const HEX_COLOR_LENGTH = 7;

	const document = $derived(editor.store.committedDocument);
	const palette = $derived(readPalette(document));
	const colors = $derived(listDocumentColors(document));
	const usage = $derived(new Map(colors.map(({ color, uses }) => [color, uses])));
	let choice = $state<Choice | undefined>();

	const savedChoice = $derived.by(() => {
		const current = choice;
		return current?.kind === 'saved'
			? palette.find((swatch) => swatch.id === current.id)
			: undefined;
	});
	const usedChoice = $derived.by(() => {
		const current = choice;
		return current?.kind === 'used'
			? colors.find(({ color }) => color === current.color)
			: undefined;
	});
	const chosenColor = $derived(savedChoice?.color ?? usedChoice?.color);
	const chosenParts = $derived(chosenColor === undefined ? undefined : splitFill(chosenColor));
	const usedIsSaved = $derived(
		usedChoice !== undefined && findSavedSwatch(document, usedChoice.color) !== undefined
	);

	function isChosen(next: Choice): boolean {
		if (!choice || choice.kind !== next.kind) return false;
		return choice.kind === 'saved'
			? next.kind === 'saved' && choice.id === next.id
			: next.kind === 'used' && choice.color === next.color;
	}

	function toggle(next: Choice) {
		choice = isChosen(next) ? undefined : next;
	}

	function resolveReplacement(input: HexInput, original: string): string {
		if (input.opacity !== undefined) return joinFill(input.color, input.opacity);
		return `${input.color}${original.slice(HEX_COLOR_LENGTH)}`.toLowerCase();
	}

	function buildOperations(next: string): Operation[] {
		if (savedChoice) return recolorSwatch(document, savedChoice.id, next);
		if (usedChoice) return replaceColor(document, usedChoice.color, next);
		return [];
	}

	function preview(color: string) {
		if (chosenColor === undefined) return;
		const operations = buildOperations(resolveReplacement({ color }, chosenColor));
		editor.store.preview({ label: m.studio_history_replace_color(), operations });
	}

	function commitColor(input: HexInput) {
		if (chosenColor === undefined) return;
		const next = resolveReplacement(input, chosenColor);
		const operations = buildOperations(next);
		if (!editor.store.commit({ label: m.studio_history_replace_color(), operations })) return;
		if (choice?.kind === 'used') choice = { kind: 'used', color: normalizeColor(next) };
	}

	function commitPalette(label: string, operations: Operation[]): boolean {
		return operations.length > 0 && editor.store.commit({ label, operations });
	}

	function save() {
		if (!usedChoice) return;
		const ids: string[] = [];
		const operations = saveSwatch(document, usedChoice.color, () => {
			const id = generateUuidV7();
			ids.push(id);
			return id;
		});
		if (commitPalette(m.studio_history_save_color(), operations)) {
			choice = { kind: 'saved', id: ids[0] };
		}
	}

	function remove() {
		if (!savedChoice) return;
		if (commitPalette(m.studio_history_remove_color(), removeSwatch(document, savedChoice.id))) {
			choice = undefined;
		}
	}

	function rename(name: string) {
		if (!savedChoice) return;
		commitPalette(m.studio_history_rename_color(), renameSwatch(document, savedChoice.id, name));
	}
</script>

<PanelSection title={m.studio_palette_title()} note={m.studio_palette_note()}>
	<div class="group">
		<h4 class="heading">{m.studio_palette_saved()}</h4>
		{#if palette.length === 0}
			<p class="empty">{m.studio_palette_saved_empty()}</p>
		{:else}
			<ul class="swatches">
				{#each palette as swatch (swatch.id)}
					{@const hex = formatHex(swatch.color)}
					<li>
						<button
							type="button"
							class="swatch"
							style:--swatch-fill={swatch.color}
							aria-pressed={isChosen({ kind: 'saved', id: swatch.id })}
							{@attach tooltip(swatch.name ?? hex)}
							aria-label={m.studio_palette_saved_swatch({
								color: swatch.name ?? hex,
								count: usage.get(normalizeColor(swatch.color)) ?? 0
							})}
							onclick={() => toggle({ kind: 'saved', id: swatch.id })}
						></button>
					</li>
				{/each}
			</ul>
		{/if}
	</div>

	<div class="group">
		<h4 class="heading">{m.studio_palette_used()}</h4>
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
							aria-pressed={isChosen({ kind: 'used', color })}
							aria-label={m.studio_palette_swatch({ color: formatHex(color), count: uses })}
							onclick={() => toggle({ kind: 'used', color })}
						></button>
					</li>
				{/each}
			</ul>
		{/if}
	</div>

	{#if chosenColor !== undefined && chosenParts}
		<div class="editor">
			<FieldRow label={savedChoice ? m.studio_palette_color() : m.studio_palette_replace()}>
				<ColorField
					label={savedChoice ? m.studio_palette_color() : m.studio_palette_replace()}
					color={chosenParts.color}
					fill={chosenColor}
					saved={false}
					onpreview={preview}
					oncancel={() => editor.store.cancelPreview()}
					oncommit={commitColor}
				/>
			</FieldRow>
			{#if savedChoice}
				<FieldRow label={m.studio_palette_name()}>
					<TextField
						label={m.studio_palette_name()}
						value={savedChoice.name ?? ''}
						placeholder={formatHex(savedChoice.color)}
						maxlength={MAX_SWATCH_NAME_LENGTH}
						oncommit={rename}
					/>
				</FieldRow>
				<ActionButton onclick={remove}>{m.studio_palette_remove()}</ActionButton>
			{:else if usedIsSaved}
				<p class="empty">{m.studio_palette_already_saved()}</p>
			{:else if canSaveSwatch(document)}
				<ActionButton onclick={save}>{m.studio_palette_save()}</ActionButton>
			{:else}
				<p class="empty">{m.studio_palette_full({ count: MAX_PALETTE_SWATCHES })}</p>
			{/if}
		</div>
	{/if}
</PanelSection>

<style>
	.group,
	.editor {
		display: grid;
		gap: var(--studio-gap-3);
	}

	.group + .group,
	.editor {
		margin-block-start: var(--studio-gap-5);
	}

	.heading {
		margin: 0;
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		font-weight: var(--font-weight-semibold);
	}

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
		margin: 0;
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
	}
</style>
