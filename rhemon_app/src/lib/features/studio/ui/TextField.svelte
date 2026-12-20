<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { collapseControlCharacters } from '#lib/features/documents/plain-text.ts';
	import { tooltip } from './tooltip.ts';

	interface Props {
		label: string;
		value: string;
		placeholder?: string;
		multiline?: boolean;
		disabled?: boolean;
		reason?: string;
		maxlength?: number;
		oncommit?: (value: string) => void;
	}

	let {
		label,
		value,
		placeholder = '',
		multiline = false,
		disabled = false,
		reason,
		maxlength,
		oncommit
	}: Props = $props();

	let draft = $state<string | undefined>();

	function commit() {
		if (draft === undefined) return;
		const next = collapseControlCharacters(draft);
		draft = undefined;
		if (next !== value) oncommit?.(next);
	}

	function handleKeydown(event: KeyboardEvent) {
		if (event.key === 'Escape') {
			draft = undefined;
			(event.currentTarget as HTMLElement).blur();
		} else if (event.key === 'Enter') {
			event.preventDefault();
			commit();
		}
	}
</script>

<div
	class={['text-field', { disabled }]}
	{@attach tooltip(disabled && reason ? { label, detail: reason } : undefined)}
>
	{#if multiline}
		<textarea
			aria-label={label}
			rows="3"
			{placeholder}
			{disabled}
			{maxlength}
			value={draft ?? value}
			oninput={(event) => (draft = event.currentTarget.value)}
			onblur={commit}
			onkeydown={handleKeydown}></textarea>
	{:else}
		<input
			type="text"
			aria-label={label}
			autocomplete="off"
			{placeholder}
			{disabled}
			{maxlength}
			value={draft ?? value}
			oninput={(event) => (draft = event.currentTarget.value)}
			onblur={commit}
			onkeydown={handleKeydown}
		/>
	{/if}
</div>

<style>
	.text-field {
		display: flex;
		min-inline-size: 0;
	}

	input,
	textarea {
		flex: 1;
		min-inline-size: 0;
		padding-inline: var(--studio-gap-4);
		border: 1px solid transparent;
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		color: var(--studio-text);
		font-size: var(--studio-font-size);
		outline: none;
		transition:
			background-color var(--studio-duration) linear,
			box-shadow var(--studio-duration) linear;
	}

	input {
		block-size: var(--studio-field-height);
	}

	textarea {
		min-block-size: calc(var(--studio-field-height) * 3);
		padding-block: var(--studio-gap-3);
		resize: vertical;
		line-height: var(--line-height-snug);
		scrollbar-width: thin;
	}

	input:hover:not(:disabled),
	textarea:hover:not(:disabled) {
		background-color: var(--studio-field-hover);
	}

	input:focus,
	textarea:focus {
		background-color: var(--studio-field);
		box-shadow: inset 0 0 0 1px var(--studio-accent);
	}

	input::placeholder,
	textarea::placeholder {
		color: var(--studio-text-subtle);
	}

	input:disabled,
	textarea:disabled {
		border-style: dashed;
		border-color: var(--studio-border-strong);
		background-color: transparent;
		color: var(--studio-text-muted);
	}

	input:disabled::placeholder,
	textarea:disabled::placeholder {
		color: var(--studio-text-disabled);
	}
</style>
