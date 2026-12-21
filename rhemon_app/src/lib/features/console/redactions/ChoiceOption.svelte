<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		type?: 'checkbox' | 'radio';
		name?: string;
		checked: boolean;
		disabled?: boolean;
		hint?: string;
		onchange: () => void;
		children: Snippet;
	}

	let {
		type = 'checkbox',
		name,
		checked,
		disabled = false,
		hint,
		onchange,
		children
	}: Props = $props();
</script>

<label class={{ disabled }}>
	<input {type} {name} {checked} {disabled} {onchange} />
	<span class="body">
		<span class="label">{@render children()}</span>
		{#if hint}
			<span class="hint">{hint}</span>
		{/if}
	</span>
</label>

<style>
	label {
		display: flex;
		align-items: flex-start;
		gap: var(--space-3);
		padding-block: var(--space-1);
		cursor: pointer;
	}

	.disabled {
		color: var(--color-text-muted);
		cursor: not-allowed;
	}

	input {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		margin-block-start: calc((1lh - var(--size-icon)) / 2);
		accent-color: var(--color-accent);
	}

	.body {
		display: grid;
		gap: var(--space-1);
		min-inline-size: 0;
		overflow-wrap: anywhere;
	}

	.hint {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
