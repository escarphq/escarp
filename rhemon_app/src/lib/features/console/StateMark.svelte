<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	interface Props {
		label: string;
		emphasized?: boolean;
	}

	let { label, emphasized = false }: Props = $props();
</script>

<span class={['state', { emphasized }]}>{label}</span>

<style>
	.state {
		display: inline-block;
		padding-inline: var(--space-2);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-full);
		color: var(--color-text-muted);
		font-size: var(--font-size-xs);
		font-weight: var(--font-weight-medium);
	}

	.emphasized {
		border-color: var(--color-warning);
		color: var(--color-warning);
	}
</style>
