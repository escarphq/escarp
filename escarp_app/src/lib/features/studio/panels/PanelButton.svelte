<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Component } from 'svelte';

	interface Props {
		label: string;
		icon: Component<{ class?: string; 'aria-hidden'?: 'true' }>;
		disabled?: boolean;
		onclick: () => void;
	}

	let { label, icon: Icon, disabled = false, onclick }: Props = $props();
</script>

<button type="button" class="panel-button" aria-label={label} title={label} {disabled} {onclick}>
	<Icon class="icon" aria-hidden="true" />
</button>

<style>
	.panel-button {
		display: inline-grid;
		place-items: center;
		inline-size: var(--size-control-sm);
		block-size: var(--size-control-sm);
		padding: 0;
		border: none;
		border-radius: var(--radius-sm);
		background: none;
		color: var(--color-text);
		cursor: pointer;
	}

	.panel-button:hover:not(:disabled) {
		background-color: var(--color-surface-muted);
	}

	.panel-button:disabled {
		opacity: var(--studio-disabled-opacity);
		cursor: not-allowed;
	}

	.panel-button :global(.icon) {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
	}
</style>
