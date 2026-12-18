<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { HTMLInputAttributes } from 'svelte/elements';

	interface Props extends Omit<HTMLInputAttributes, 'type' | 'value'> {
		label: string;
		value?: string;
		type?: 'text' | 'email' | 'password' | 'search' | 'url' | 'tel';
		hint?: string;
		error?: string;
	}

	const generatedId = $props.id();

	let {
		label,
		value = $bindable(''),
		type = 'text',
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
	<input
		{...rest}
		{id}
		{type}
		bind:value
		class={[className, { invalid: Boolean(error) }]}
		aria-invalid={invalid}
		aria-describedby={describedBy}
	/>
	{#if hint}
		<p id={hintId} class="hint">{hint}</p>
	{/if}
	{#if error}
		<p id={errorId} class="error"><span class="error-cue">Error:</span> {error}</p>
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

	input {
		min-block-size: var(--size-control);
		padding-inline: var(--space-3);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		color: var(--color-text);
	}

	input.invalid {
		border-color: var(--color-danger);
	}

	input:disabled {
		background-color: var(--color-surface-muted);
		border-color: var(--color-border);
		color: var(--color-text-muted);
		cursor: not-allowed;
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
