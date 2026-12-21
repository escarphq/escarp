<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		label: string;
		name: string;
		value: string;
		error?: string;
	}

	let { label, name, value = $bindable(), error }: Props = $props();

	const id = $props.id();
</script>

<div class="field">
	<label for={id}>{label}</label>
	<input
		{id}
		{name}
		type="date"
		bind:value
		class={{ invalid: Boolean(error) }}
		aria-invalid={error ? true : undefined}
		aria-describedby={error ? `${id}-error` : undefined}
	/>
	{#if error}
		<p id="{id}-error"><span>{m.field_error_cue()}</span> {error}</p>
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

	input {
		min-inline-size: 0;
		min-block-size: var(--size-control);
		padding-inline: var(--space-3);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		color: var(--color-text);
	}

	.invalid {
		border-color: var(--color-danger);
	}

	p {
		color: var(--color-danger);
		font-size: var(--font-size-sm);
	}

	span {
		font-weight: var(--font-weight-semibold);
	}
</style>
