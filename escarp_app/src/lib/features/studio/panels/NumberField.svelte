<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	interface Props {
		label: string;
		name: string;
		value: number;
		unit?: string;
		min?: number;
		disabled?: boolean;
		oncommit: (value: number) => void;
	}

	let { label, name, value, unit, min, disabled = false, oncommit }: Props = $props();

	const inputId = $props.id();

	let draft = $derived<number | null>(value);

	function commit() {
		if (draft === null || !Number.isFinite(draft) || (min !== undefined && draft < min)) {
			draft = value;
			return;
		}
		if (draft !== value) oncommit(draft);
	}

	function handleKeydown(event: KeyboardEvent) {
		if (event.key === 'Enter') commit();
		if (event.key === 'Escape') draft = value;
	}
</script>

<div class="number-field">
	<label for={inputId}>
		<span aria-hidden="true">{label}</span>
		<span class="visually-hidden">{name}</span>
	</label>
	<input
		id={inputId}
		type="number"
		bind:value={draft}
		{min}
		{disabled}
		onblur={commit}
		onkeydown={handleKeydown}
	/>
	{#if unit}
		<span class="unit" aria-hidden="true">{unit}</span>
	{/if}
</div>

<style>
	.number-field {
		position: relative;
		display: grid;
		grid-template-columns: auto minmax(0, 1fr) auto;
		align-items: center;
		gap: var(--space-2);
		padding-inline: var(--space-2);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-sm);
		background-color: var(--color-surface);
	}

	.number-field:focus-within {
		outline: var(--border-width-thick) solid var(--color-focus-ring);
		outline-offset: var(--border-width-thin);
	}

	label,
	.unit {
		color: var(--color-text-muted);
		font-size: var(--font-size-xs);
	}

	input {
		inline-size: 100%;
		min-inline-size: 0;
		padding-block: var(--space-1);
		border: none;
		background: none;
		color: inherit;
		font-size: var(--font-size-sm);
		font-variant-numeric: tabular-nums;
	}

	input:focus-visible {
		outline: none;
	}

	input:disabled {
		color: var(--color-text-muted);
	}
</style>
