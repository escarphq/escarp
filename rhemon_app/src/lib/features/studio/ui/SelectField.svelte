<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts" generics="Value extends string">
	interface Option {
		value: Value;
		label: string;
	}

	interface Props {
		label: string;
		options: readonly Option[];
		value: Value;
		hiddenLabel?: boolean;
		disabled?: boolean;
		error?: string;
		onchange: (value: Value) => void;
	}

	let {
		label,
		options,
		value,
		hiddenLabel = false,
		disabled = false,
		error,
		onchange
	}: Props = $props();

	const id = $props.id();

	function change(selected: string) {
		const option = options.find((candidate) => candidate.value === selected);
		if (option) onchange(option.value);
	}
</script>

<div class="field">
	<label for={id} class={{ 'visually-hidden': hiddenLabel }}>{label}</label>
	<select
		{id}
		{value}
		{disabled}
		aria-invalid={error !== undefined}
		aria-describedby={error ? `${id}-error` : undefined}
		onchange={(event) => change(event.currentTarget.value)}
	>
		{#each options as option (option.value)}
			<option value={option.value}>{option.label}</option>
		{/each}
	</select>
	{#if error}
		<p id="{id}-error" class="error">{error}</p>
	{/if}
</div>

<style>
	.field {
		display: grid;
		gap: var(--studio-gap-3);
		min-inline-size: 0;
	}

	label {
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
	}

	select {
		min-inline-size: 0;
		block-size: var(--studio-control-height);
		padding-inline: var(--studio-gap-3);
		border: 1px solid var(--studio-field-border, transparent);
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		color: var(--studio-text);
		font-size: var(--studio-font-size);
		outline: none;
	}

	select:hover:enabled {
		background-color: var(--studio-field-hover);
	}

	select:focus-visible {
		box-shadow: inset 0 0 0 1px var(--studio-field-focus, var(--studio-accent));
	}

	select[aria-invalid='true'] {
		box-shadow: inset 0 0 0 1px var(--studio-danger);
	}

	select:disabled {
		color: var(--studio-text-subtle);
	}

	option {
		background-color: var(--studio-panel);
		color: var(--studio-text);
	}

	.error {
		color: var(--studio-danger);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>
