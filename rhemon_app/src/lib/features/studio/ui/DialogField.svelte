<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { FullAutoFill, HTMLInputAttributes } from 'svelte/elements';

	interface Props extends Pick<
		HTMLInputAttributes,
		'type' | 'placeholder' | 'maxlength' | 'disabled' | 'autofocus'
	> {
		label: string;
		value: string;
		multiline?: boolean;
		hint?: string;
		error?: string;
		oninput?: () => void;
		onblur?: () => void;
	}

	const AUTOCOMPLETE: FullAutoFill = 'off';

	let {
		label,
		value = $bindable(),
		multiline = false,
		type = 'text',
		hint,
		error,
		...rest
	}: Props = $props();

	const id = $props.id();
	const description = $derived(error ?? hint);
	const attributes = $derived({
		id,
		autocomplete: AUTOCOMPLETE,
		'aria-invalid': error !== undefined,
		'aria-describedby': description ? `${id}-hint` : undefined,
		...rest
	});
</script>

<div class="field">
	<label for={id}>{label}</label>
	{#if multiline}
		<textarea rows="3" bind:value {...attributes}></textarea>
	{:else}
		<input {type} spellcheck="false" bind:value {...attributes} />
	{/if}
	{#if description}
		<p id="{id}-hint" class={['hint', { error: error !== undefined }]}>{description}</p>
	{/if}
</div>

<style>
	.field {
		display: grid;
		gap: var(--studio-gap-3);
	}

	label {
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
	}

	input,
	textarea {
		min-inline-size: 0;
		padding-inline: var(--studio-gap-4);
		border: 1px solid var(--studio-field-border, transparent);
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		color: var(--studio-text);
		font-size: var(--studio-font-size);
		outline: none;
		user-select: text;
	}

	input {
		block-size: var(--studio-control-height);
	}

	textarea {
		padding-block: var(--studio-gap-3);
		line-height: var(--line-height-snug);
		resize: vertical;
		scrollbar-width: thin;
	}

	input:focus,
	textarea:focus {
		box-shadow: inset 0 0 0 1px var(--studio-field-focus, var(--studio-accent));
	}

	input[aria-invalid='true'],
	textarea[aria-invalid='true'] {
		box-shadow: inset 0 0 0 1px var(--studio-danger);
	}

	input::placeholder,
	textarea::placeholder {
		color: var(--studio-text-subtle);
	}

	input:disabled,
	textarea:disabled {
		color: var(--studio-text-subtle);
	}

	.hint {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}

	.hint.error {
		color: var(--studio-danger);
	}
</style>
