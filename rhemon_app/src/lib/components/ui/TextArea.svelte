<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { HTMLTextareaAttributes } from 'svelte/elements';
	import { m } from '#lib/paraglide/messages.js';

	interface Props extends Omit<HTMLTextareaAttributes, 'value'> {
		label: string;
		value?: string;
		hint?: string;
		error?: string;
	}

	const generatedId = $props.id();

	let {
		label,
		value = $bindable(''),
		hint,
		error,
		id = generatedId,
		class: className,
		'aria-describedby': describedByFromProps,
		'aria-invalid': invalidFromProps,
		...rest
	}: Props = $props();

	const hintId = $derived(`${id}-hint`);
	const errorId = $derived(`${id}-error`);
	const describedBy = $derived(
		[describedByFromProps, hint ? hintId : undefined, error ? errorId : undefined]
			.filter(Boolean)
			.join(' ') || undefined
	);
	const invalid = $derived(error ? true : invalidFromProps);
</script>

<div class="field">
	<label for={id}>{label}</label>
	<textarea
		{...rest}
		{id}
		bind:value
		class={[className, { invalid: Boolean(error) }]}
		aria-invalid={invalid}
		aria-describedby={describedBy}></textarea>
	{#if hint}
		<p id={hintId} class="hint">{hint}</p>
	{/if}
	{#if error}
		<p id={errorId} class="error"><span class="error-cue">{m.field_error_cue()}</span> {error}</p>
	{/if}
</div>

<style>
	.field {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
	}

	label {
		font-weight: var(--font-weight-medium);
	}

	textarea {
		min-block-size: calc(var(--size-control) * 3);
		padding: var(--space-2) var(--space-3);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		color: var(--color-text);
		line-height: var(--line-height-normal);
		resize: vertical;
		field-sizing: content;
	}

	textarea.invalid {
		border-color: var(--color-danger);
	}

	p {
		font-size: var(--font-size-sm);
	}

	.hint {
		color: var(--color-text-muted);
	}

	.error {
		color: var(--color-danger);
	}

	.error-cue {
		font-weight: var(--font-weight-semibold);
	}
</style>
