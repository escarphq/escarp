<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		navigation?: Snippet;
		children: Snippet;
	}

	let { navigation, children }: Props = $props();
</script>

<div class="help-columns">
	{#if navigation}
		<div class="wide-only">{@render navigation()}</div>
	{/if}
	<div class="content">{@render children()}</div>
	{#if navigation}
		<div class="narrow-only">{@render navigation()}</div>
	{/if}
</div>

<style>
	.help-columns {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-7) var(--gap-margin-column);
		align-items: start;
	}

	.content {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-5);
		min-inline-size: 0;
	}

	.wide-only {
		display: none;
	}

	@container help-page (width >= 64rem) {
		.help-columns {
			grid-template-columns: var(--size-margin-column) minmax(0, 1fr);
		}

		.wide-only {
			position: sticky;
			inset-block-start: var(--space-5);
			display: block;
			max-block-size: calc(100dvh - 2 * var(--space-5));
			margin-inline-start: calc(-1 * var(--space-3));
			padding-inline-start: var(--space-3);
			overflow-y: auto;
			scrollbar-width: thin;
		}

		.content {
			grid-column: 2;
		}

		.narrow-only {
			display: none;
		}
	}
</style>
