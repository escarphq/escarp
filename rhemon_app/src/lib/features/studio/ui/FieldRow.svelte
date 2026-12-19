<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		label: string;
		columns?: 1 | 2;
		children: Snippet;
	}

	let { label, columns = 1, children }: Props = $props();
</script>

<div class="field-row">
	<span class="label">{label}</span>
	<div class={['controls', `columns-${columns}`]}>
		{@render children()}
	</div>
</div>

<style>
	.field-row {
		display: grid;
		grid-template-columns: var(--studio-field-label-width) minmax(0, 1fr);
		align-items: center;
		gap: var(--studio-gap-4);
	}

	.label {
		overflow: hidden;
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.controls {
		display: grid;
		align-items: center;
		gap: var(--studio-gap-3);
		min-inline-size: 0;
	}

	.columns-2 {
		grid-template-columns: repeat(2, minmax(0, 1fr));
	}
</style>
