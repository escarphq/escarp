<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		title: string;
		lead?: string;
		language?: string;
		direction?: 'ltr' | 'rtl' | 'auto';
		actions?: Snippet;
	}

	let { title, lead, language, direction, actions }: Props = $props();
</script>

<header class="page-heading">
	<h1 lang={language} dir={direction}>{title}</h1>
	{#if lead}<p>{lead}</p>{/if}
	{#if actions}<div class="actions">{@render actions()}</div>{/if}
</header>

<style>
	.page-heading {
		display: grid;
		grid-template-columns: minmax(0, 1fr) auto;
		gap: var(--space-1) var(--space-4);
	}

	h1 {
		font-size: var(--font-size-page-title);
		letter-spacing: var(--letter-spacing-tight);
		overflow-wrap: anywhere;
	}

	.actions {
		grid-area: 1 / 2 / span 2;
	}

	.actions > :global(button) {
		min-block-size: var(--size-control-sm);
		padding-inline: var(--space-3);
		font-size: var(--font-size-sm);
	}

	p {
		grid-column: 1;
		max-inline-size: var(--measure-reading);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	@media (width < 48rem) {
		h1 {
			font-size: var(--font-size-2xl);
		}

		.actions {
			grid-area: auto / 1;
			margin-block-start: var(--space-2);
		}
	}
</style>
