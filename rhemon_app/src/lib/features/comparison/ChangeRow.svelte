<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import ActionLabel from './ActionLabel.svelte';
	import type { Change } from './api.ts';
	import { describeElement } from './labels.ts';

	interface Props {
		changes: readonly Change[];
		children?: Snippet;
	}

	let { changes, children }: Props = $props();
</script>

<li>
	<h4>
		{describeElement(changes[0])}
		{#each changes as change (change.id)}
			<ActionLabel {change} />
		{/each}
	</h4>
	{#if children}<div class="content">{@render children()}</div>{/if}
</li>

<style>
	li {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-1) var(--space-5);
		padding-block: var(--space-2);
	}

	h4 {
		display: flex;
		flex-wrap: wrap;
		align-content: start;
		align-items: baseline;
		column-gap: var(--space-2);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
		line-height: var(--line-height-normal);
	}

	.content {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-3);
		min-inline-size: 0;
	}

	@media (width >= 48rem) {
		li {
			grid-template-columns: 9rem minmax(0, 1fr);
		}
	}
</style>
