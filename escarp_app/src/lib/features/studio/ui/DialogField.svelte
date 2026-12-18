<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { HTMLInputAttributes } from 'svelte/elements';

	interface Props extends Omit<HTMLInputAttributes, 'value' | 'class'> {
		label: string;
		value: string;
		hint?: string;
		error?: string;
	}

	let { label, value = $bindable(), hint, error, ...rest }: Props = $props();

	const id = $props.id();
	const description = $derived(error ?? hint);
</script>

<div class="field">
	<label for={id}>{label}</label>
	<input
		{id}
		type="text"
		autocomplete="off"
		spellcheck="false"
		aria-invalid={error !== undefined}
		aria-describedby={description ? `${id}-hint` : undefined}
		bind:value
		{...rest}
	/>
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

	input {
		block-size: var(--studio-control-height);
		padding-inline: var(--studio-gap-4);
		border: 1px solid transparent;
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		color: var(--studio-text);
		font-size: var(--studio-font-size);
		outline: none;
		user-select: text;
	}

	input:focus {
		box-shadow: inset 0 0 0 1px var(--studio-accent);
	}

	input[aria-invalid='true'] {
		box-shadow: inset 0 0 0 1px var(--studio-danger);
	}

	input::placeholder {
		color: var(--studio-text-subtle);
	}

	input:disabled {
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
