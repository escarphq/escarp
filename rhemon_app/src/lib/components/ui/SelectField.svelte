<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts" generics="Value extends string">
	import type { HTMLSelectAttributes } from 'svelte/elements';
	import { m } from '#lib/paraglide/messages.js';

	interface Option {
		value: Value;
		label: string;
	}

	interface Props extends Omit<HTMLSelectAttributes, 'value'> {
		label: string;
		options: readonly Option[];
		value: Value;
		hint?: string;
		error?: string;
	}

	const generatedId = $props.id();

	let {
		label,
		options,
		value = $bindable(),
		hint,
		error,
		id = generatedId,
		...rest
	}: Props = $props();

	const describedBy = $derived(
		[hint ? `${id}-hint` : undefined, error ? `${id}-error` : undefined]
			.filter(Boolean)
			.join(' ') || undefined
	);
</script>

<div class="field">
	<label for={id}>{label}</label>
	<select
		{...rest}
		{id}
		bind:value
		class={{ invalid: Boolean(error) }}
		aria-invalid={error ? true : undefined}
		aria-describedby={describedBy}
	>
		{#each options as option (option.value)}
			<option value={option.value}>{option.label}</option>
		{/each}
	</select>
	{#if hint}
		<p id="{id}-hint" class="hint">{hint}</p>
	{/if}
	{#if error}
		<p id="{id}-error" class="error">
			<span class="error-cue">{m.field_error_cue()}</span>
			{error}
		</p>
	{/if}
</div>

<style>
	.field {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
		min-inline-size: 0;
	}

	label {
		font-weight: var(--font-weight-medium);
	}

	select {
		max-inline-size: 100%;
		min-block-size: var(--size-control);
		padding-inline: var(--space-3);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		color: var(--color-text);
		font: inherit;
	}

	select.invalid {
		border-color: var(--color-danger);
	}

	select:disabled {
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
