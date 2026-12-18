<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveShapeFill } from '#lib/features/documents/shapes.ts';

	interface Props {
		value: string;
		disabled?: boolean;
		oncommit: (value: string) => void;
	}

	let { value, disabled = false, oncommit }: Props = $props();

	const inputId = $props.id();
	const errorId = `${inputId}-error`;

	let draft = $derived(value);

	const valid = $derived(resolveShapeFill(draft.trim()) !== undefined);

	function commit() {
		const fill = resolveShapeFill(draft.trim())?.toLowerCase();
		if (fill !== undefined && fill !== value) oncommit(fill);
	}

	function handleKeydown(event: KeyboardEvent) {
		if (event.key === 'Enter') commit();
		if (event.key === 'Escape') draft = value;
	}
</script>

<div class="fill-field">
	<label for={inputId}>Fill</label>
	<div class={['control', { invalid: !valid }]}>
		<span class="swatch" style:--swatch-color={valid ? draft : 'transparent'}></span>
		<input
			id={inputId}
			type="text"
			spellcheck="false"
			autocomplete="off"
			bind:value={draft}
			{disabled}
			aria-invalid={!valid}
			aria-describedby={valid ? undefined : errorId}
			onblur={commit}
			onkeydown={handleKeydown}
		/>
	</div>
	{#if !valid}
		<p id={errorId} class="error">Use #rrggbb or #rrggbbaa.</p>
	{/if}
</div>

<style>
	.fill-field {
		display: grid;
		gap: var(--space-1);
	}

	label {
		color: var(--color-text-muted);
		font-size: var(--font-size-xs);
	}

	.control {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		padding-inline: var(--space-2);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-sm);
		background-color: var(--color-surface);
	}

	.control:focus-within {
		outline: var(--border-width-thick) solid var(--color-focus-ring);
		outline-offset: var(--border-width-thin);
	}

	.invalid {
		border-color: var(--color-danger);
	}

	.swatch {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-sm);
		background-color: var(--swatch-color);
	}

	input {
		flex: 1;
		min-inline-size: 0;
		padding-block: var(--space-1);
		border: none;
		background: none;
		color: inherit;
		font-family: var(--font-family-mono);
		font-size: var(--font-size-sm);
	}

	input:focus-visible {
		outline: none;
	}

	.error {
		color: var(--color-danger);
		font-size: var(--font-size-xs);
	}
</style>
