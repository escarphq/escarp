<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		action: 'added' | 'removed';
		children: Snippet;
	}

	let { action, children }: Props = $props();
</script>

<div class={action}>{@render children()}</div>

<style>
	div {
		min-inline-size: 0;
		padding-inline-start: var(--space-3);
		border-inline-start: var(--border-width-thick) solid var(--color-success);
	}

	.removed {
		border-inline-start-color: var(--color-danger);
		border-inline-start-style: dashed;
	}
</style>
