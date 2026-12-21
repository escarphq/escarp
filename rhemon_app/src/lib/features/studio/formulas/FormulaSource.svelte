<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import FormulaBlock from '#lib/features/formulas/FormulaBlock.svelte';
	import type { FormulaDisplay } from '#lib/features/formulas/math-tree.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { describeFormulaProblem } from './describe-problem.ts';
	import FormulaPalette from './FormulaPalette.svelte';
	import { FormulaPreview } from './formula-preview.svelte.ts';
	import { insertSnippet } from './snippets.ts';

	interface Props {
		tex: string;
		display: FormulaDisplay;
		maxlength: number;
		rows: number;
		disabled?: boolean;
		oninput: (tex: string) => string;
		onkeydown?: (event: KeyboardEvent) => void;
	}

	let { tex, display, maxlength, rows, disabled = false, oninput, onkeydown }: Props = $props();

	const EXAMPLE = '\\frac{a}{b}';

	const problemId = $props.id();

	let field: HTMLTextAreaElement | undefined = $state();

	const preview = new FormulaPreview(() => ({ tex, display }));
	const result = $derived(preview.result);
	const broken = $derived(result?.problem !== undefined && result.problem.code !== 'empty');

	function handleInput(event: Event & { currentTarget: HTMLTextAreaElement }) {
		const { currentTarget } = event;
		const accepted = oninput(currentTarget.value);
		if (currentTarget.value !== accepted) currentTarget.value = accepted;
	}

	function insert(template: string) {
		if (!field || disabled) return;
		field.focus();
		const { selectionStart: start, selectionEnd: end } = field;
		const { text, caret } = insertSnippet(field.value, { start, end }, template);
		if (field.value.length - (end - start) + text.length > maxlength) return;
		if (!document.execCommand('insertText', false, text)) {
			field.setRangeText(text, start, end);
			field.dispatchEvent(new Event('input', { bubbles: true }));
		}
		field.setSelectionRange(caret, caret);
	}
</script>

<div class="formula-source">
	<textarea
		bind:this={field}
		class={{ broken }}
		data-formula-source
		aria-label={m.studio_formula_source()}
		aria-invalid={broken}
		aria-describedby={problemId}
		dir="ltr"
		autocomplete="off"
		autocapitalize="off"
		spellcheck="false"
		placeholder={EXAMPLE}
		{rows}
		{maxlength}
		{disabled}
		value={tex}
		oninput={handleInput}
		{onkeydown}></textarea>
	{#if !disabled}
		<FormulaPalette oninsert={insert} />
	{/if}
	<div class="preview">
		{#if result?.formula}
			<FormulaBlock formula={result.formula} />
		{/if}
		<p id={problemId} class={['problem', { broken }]} role="status">
			{result?.problem ? describeFormulaProblem(result.problem) : ''}
		</p>
	</div>
</div>

<style>
	.formula-source {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--studio-gap-3);
	}

	textarea {
		min-inline-size: 0;
		padding: var(--studio-gap-3) var(--studio-gap-4);
		border: 0;
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		color: var(--studio-text);
		font-family: var(--font-family-mono);
		font-size: var(--studio-font-size);
		line-height: var(--line-height-normal);
		outline: none;
		resize: vertical;
		scrollbar-width: thin;
		user-select: text;
	}

	textarea:hover:not(:disabled) {
		background-color: var(--studio-field-hover);
	}

	textarea:focus {
		box-shadow: inset 0 0 0 1px var(--studio-accent);
	}

	textarea.broken {
		box-shadow: inset 0 0 0 1px var(--studio-danger);
	}

	textarea::placeholder {
		color: var(--studio-text-subtle);
	}

	.preview {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		align-content: center;
		min-block-size: calc(var(--studio-field-height) * 2);
		padding: var(--studio-gap-3) var(--studio-gap-4);
		border: 1px solid var(--studio-border);
		border-radius: var(--studio-radius);
		color: var(--studio-text);
		font-size: var(--font-size-md);
		text-align: center;
	}

	.problem {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
		overflow-wrap: anywhere;
		text-align: start;
	}

	.problem:empty {
		display: none;
	}

	.problem.broken {
		color: var(--studio-danger);
	}
</style>
