<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts" generics="Value extends string">
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import { tooltip } from './tooltip.ts';

	interface Props {
		label: string;
		options: readonly { value: Value; label: string }[];
		value: Value | undefined;
		placeholder?: string;
		disabled?: boolean;
		reason?: string;
		onchange?: (value: Value) => void;
	}

	let {
		label,
		options,
		value,
		placeholder = '',
		disabled = false,
		reason,
		onchange
	}: Props = $props();

	function select(event: Event & { currentTarget: HTMLSelectElement }) {
		const selected = options.find((option) => option.value === event.currentTarget.value);
		if (selected) onchange?.(selected.value);
	}
</script>

<div
	class={['select', { disabled }]}
	{@attach tooltip(disabled && reason ? { label, detail: reason } : undefined)}
>
	<select aria-label={label} {disabled} value={value ?? ''} onchange={select}>
		{#if value === undefined}
			<option value="" disabled>{placeholder}</option>
		{/if}
		{#each options as option (option.value)}
			<option value={option.value}>{option.label}</option>
		{/each}
	</select>
	<ChevronDown class="studio-icon chevron" aria-hidden="true" />
</div>

<style>
	.select {
		position: relative;
		display: flex;
		min-inline-size: 0;
	}

	select {
		flex: 1;
		min-inline-size: 0;
		block-size: var(--studio-field-height);
		padding-inline: var(--studio-gap-4) calc(var(--studio-icon-size-sm) + var(--studio-gap-4));
		border: 1px solid transparent;
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		color: var(--studio-text);
		font-size: var(--studio-font-size);
		appearance: none;
		outline: none;
		transition:
			background-color var(--studio-duration) linear,
			box-shadow var(--studio-duration) linear;
	}

	select:hover:not(:disabled) {
		background-color: var(--studio-field-hover);
	}

	select:focus-visible {
		box-shadow: inset 0 0 0 1px var(--studio-accent);
	}

	select:disabled {
		border-style: dashed;
		border-color: var(--studio-border-strong);
		background-color: transparent;
		color: var(--studio-text-muted);
	}

	.select :global(.chevron) {
		position: absolute;
		inset-block-start: 50%;
		inset-inline-end: var(--studio-gap-3);
		inline-size: var(--studio-font-size);
		block-size: var(--studio-font-size);
		color: var(--studio-text-subtle);
		transform: translateY(-50%);
		pointer-events: none;
	}

	.disabled :global(.chevron) {
		color: var(--studio-text-disabled);
	}
</style>
