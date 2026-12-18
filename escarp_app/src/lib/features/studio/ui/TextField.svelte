<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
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
		const next = draft;
		draft = undefined;
		if (next !== value) oncommit?.(next);
	}

	function handleKeydown(event: KeyboardEvent) {
		if (event.key === 'Escape') {
			draft = undefined;
			(event.currentTarget as HTMLElement).blur();
		} else if (event.key === 'Enter' && (!multiline || event.ctrlKey || event.metaKey)) {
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
		background-color: var(--studio-raised);
		outline: none;
	}

	input {
		block-size: var(--studio-control-height);
	}

	textarea {
		padding-block: var(--studio-gap-3);
		resize: vertical;
		line-height: var(--line-height-snug);
	}

	input:hover:not(:disabled),
	textarea:hover:not(:disabled) {
		border-color: var(--studio-border-strong);
	}

	input:focus,
	textarea:focus {
		border-color: var(--studio-accent);
	}

	input::placeholder,
	textarea::placeholder {
		color: var(--studio-text-subtle);
	}

	.disabled input,
	.disabled textarea {
		background-color: color-mix(in oklch, var(--studio-raised) 55%, transparent);
		color: var(--studio-text-disabled);
	}
</style>
