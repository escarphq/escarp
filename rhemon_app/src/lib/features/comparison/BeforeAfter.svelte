<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		before?: Snippet;
		after?: Snippet;
	}

	let { before, after }: Props = $props();
</script>

<dl>
	{#if before}
		<div>
			<dt>{m.comparison_before()}</dt>
			<dd>{@render before()}</dd>
		</div>
	{/if}
	{#if after}
		<div>
			<dt>{m.comparison_after()}</dt>
			<dd>{@render after()}</dd>
		</div>
	{/if}
</dl>

<style>
	dl,
	div {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-1);
	}

	dl {
		gap: var(--space-3) var(--space-6);
	}

	dt {
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
	}

	dd {
		min-inline-size: 0;
		overflow-wrap: anywhere;
	}

	@media (width >= 48rem) {
		dl {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}

		div {
			align-content: start;
		}
	}
</style>
