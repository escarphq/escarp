<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { MAX_ALT_LENGTH, MAX_INLINE_FORMULA_LENGTH } from '#lib/features/documents/limits.ts';
	import { collapseControlCharacters } from '#lib/features/documents/plain-text.ts';
	import { m } from '#lib/paraglide/messages.js';
	import ActionButton from '../ui/ActionButton.svelte';
	import FormulaSource from './FormulaSource.svelte';
	import type { MathDraft } from './math-draft.ts';

	interface Props {
		draft: MathDraft;
		existing: boolean;
		anchor: { left: number; top: number; bottom: number };
		onchange: (draft: MathDraft) => void;
		onapply: () => void;
		oncancel: () => void;
	}

	const SOURCE_ROWS = 2;
	const ANCHOR_GAP = 8;

	let { draft, existing, anchor, onchange, onapply, oncancel }: Props = $props();

	let popover: HTMLDivElement | undefined = $state();
	let width = $state(0);
	let height = $state(0);
	let viewportWidth = $state(0);
	let viewportHeight = $state(0);

	const left = $derived(
		Math.max(ANCHOR_GAP, Math.min(anchor.left, viewportWidth - width - ANCHOR_GAP))
	);
	const top = $derived.by(() => {
		const below = anchor.bottom + ANCHOR_GAP;
		if (below + height + ANCHOR_GAP <= viewportHeight) return below;
		return Math.max(ANCHOR_GAP, anchor.top - height - ANCHOR_GAP);
	});

	onMount(() => {
		if (!popover) return;
		popover.showPopover();
		const field = popover.querySelector('textarea');
		field?.focus({ preventScroll: true });
		field?.select();
	});

	function handleKeydown(event: KeyboardEvent) {
		const inField =
			event.target instanceof HTMLTextAreaElement || event.target instanceof HTMLInputElement;
		if (event.key === 'Escape') {
			event.preventDefault();
			event.stopPropagation();
			oncancel();
		} else if (event.key === 'Enter' && inField && !event.isComposing) {
			event.preventDefault();
			event.stopPropagation();
			onapply();
		}
	}

	function changeSource(text: string): string {
		const tex = collapseControlCharacters(text);
		onchange({ ...draft, tex });
		return tex;
	}
</script>

<svelte:window bind:innerWidth={viewportWidth} bind:innerHeight={viewportHeight} />

<div
	bind:this={popover}
	bind:offsetWidth={width}
	bind:offsetHeight={height}
	class="inline-formula-editor"
	popover="manual"
	role="dialog"
	tabindex="-1"
	aria-label={existing ? m.studio_formula_edit() : m.studio_formula_insert()}
	style:left="{left}px"
	style:top="{top}px"
	onkeydowncapture={handleKeydown}
>
	<FormulaSource
		tex={draft.tex}
		display="inline"
		maxlength={MAX_INLINE_FORMULA_LENGTH}
		rows={SOURCE_ROWS}
		oninput={changeSource}
	/>
	<input
		class="description"
		type="text"
		autocomplete="off"
		aria-label={m.studio_formula_description()}
		placeholder={m.studio_formula_description()}
		maxlength={MAX_ALT_LENGTH}
		value={draft.alt}
		oninput={(event) => onchange({ ...draft, alt: event.currentTarget.value })}
	/>
	<div class="actions">
		<ActionButton onclick={oncancel}>{m.studio_formula_cancel()}</ActionButton>
		<ActionButton primary onclick={onapply}>
			{existing && draft.tex.trim() === '' ? m.studio_format_remove() : m.studio_format_apply()}
		</ActionButton>
	</div>
</div>

<style>
	.inline-formula-editor {
		position: fixed;
		inset: auto;
		inline-size: 20rem;
		max-inline-size: calc(100vw - 2 * var(--studio-gap-4));
		margin: 0;
		padding: var(--studio-gap-4);
		border: 0;
		border-radius: var(--studio-radius-lg);
		background-color: var(--studio-panel);
		box-shadow: var(--studio-shadow-menu);
		color: var(--studio-text);
		font-family: var(--font-family-sans);
		font-size: var(--studio-font-size);
		line-height: var(--studio-line-height);
	}

	.inline-formula-editor:popover-open {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--studio-gap-3);
	}

	.description {
		min-inline-size: 0;
		block-size: var(--studio-field-height);
		padding-inline: var(--studio-gap-4);
		border: 0;
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		color: var(--studio-text);
		font-size: var(--studio-font-size);
		outline: none;
		user-select: text;
	}

	.description:focus {
		box-shadow: inset 0 0 0 1px var(--studio-accent);
	}

	.description::placeholder {
		color: var(--studio-text-subtle);
	}

	.actions {
		display: flex;
		justify-content: flex-end;
		gap: var(--studio-gap-3);
	}
</style>
