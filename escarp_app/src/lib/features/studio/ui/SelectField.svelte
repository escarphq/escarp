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
		block-size: var(--studio-control-height);
		padding-inline: var(--studio-gap-4) 1.5rem;
		border: 1px solid transparent;
		border-radius: var(--studio-radius);
		background-color: var(--studio-raised);
		appearance: none;
		outline: none;
	}

	select:hover:not(:disabled) {
		border-color: var(--studio-border-strong);
	}

	select:focus-visible {
		border-color: var(--studio-accent);
	}

	select:disabled {
		background-color: color-mix(in oklch, var(--studio-raised) 55%, transparent);
		color: var(--studio-text-disabled);
	}

	.select :global(.chevron) {
		position: absolute;
		inset-block-start: 50%;
		inset-inline-end: var(--studio-gap-3);
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
		color: var(--studio-text-subtle);
		transform: translateY(-50%);
		pointer-events: none;
	}
</style>
